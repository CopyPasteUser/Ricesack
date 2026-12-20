//! Memory-lean, cancellable, single-filesystem directory scanner.
//!
//! The result is an arena ([`Tree`]): one compact [`Node`] per kept entry, children of a
//! folder stored contiguously, all names in one byte pool, no `PathBuf` per node. Paths are
//! rebuilt on demand from the chain of ancestors ([`Tree::path_of`]).
//!
//! To keep memory flat, every folder keeps all its sub-folders plus its [`TOP_FILES`] largest
//! files as separate entries; the remaining files are folded into one [`Kind::Other`] node
//! that stores their exact count and exact total size. Totals therefore stay exact.
use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::{BinaryHeap, HashSet},
    ffi::{OsStr, OsString},
    fs, io,
    ops::Range,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

/// Largest files kept as individual entries per folder.
pub const TOP_FILES: usize = 25;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(50);
/// Virtual file systems directly below `/` that are never scanned.
const VIRTUAL_DIRS: [&str; 4] = ["proc", "sys", "dev", "run"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Dir,
    File,
    /// Aggregate of the smaller files of one folder (`files` = count, `size` = exact total).
    Other,
}

/// 16 bytes per entry. The name lives in the pool as `[len: u8][bytes]`; its offset shares a
/// `u32` with the 2 bit [`Kind`]. `aux` is the index of the [`DirInfo`] for folders and the
/// file count for aggregates; plain files need nothing more.
#[derive(Clone, Debug)]
pub struct Node {
    /// Total bytes (apparent size) of this entry, including everything below it.
    pub size: u64,
    name_kind: u32,
    aux: u32,
}

/// Child range and file count of one folder (only folders pay for these 12 bytes).
#[derive(Clone, Copy, Debug, Default)]
struct DirInfo {
    first_child: u32,
    child_count: u32,
    files: u32,
}

const KIND_SHIFT: u32 = 30;
const OFF_MASK: u32 = (1 << KIND_SHIFT) - 1;

fn name_at(names: &[u8], off: usize) -> &[u8] {
    let len = usize::from(names[off]);
    &names[off + 1..off + 1 + len]
}

impl Node {
    pub fn kind(&self) -> Kind {
        match self.name_kind >> KIND_SHIFT {
            0 => Kind::Dir,
            1 => Kind::File,
            _ => Kind::Other,
        }
    }

    pub fn is_dir(&self) -> bool {
        self.kind() == Kind::Dir
    }

    fn name_off(&self) -> usize {
        (self.name_kind & OFF_MASK) as usize
    }
}

/// Arena of nodes. Index 0 is the scanned root.
#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Node>,
    dirs: Vec<DirInfo>,
    names: Vec<u8>,
}

impl Default for Tree {
    fn default() -> Self {
        // Offset 0 is the shared empty name.
        Self {
            nodes: Vec::new(),
            dirs: Vec::new(),
            names: vec![0],
        }
    }
}

impl Tree {
    pub const ROOT: u32 = 0;

    fn push(&mut self, name: &[u8], kind: Kind, size: u64, files: u64) -> u32 {
        let id = u32::try_from(self.nodes.len()).unwrap_or(u32::MAX);
        let name = &name[..name.len().min(255)];
        let off = if name.is_empty() || self.names.len() >= OFF_MASK as usize - 256 {
            0
        } else {
            let off = self.names.len();
            self.names.push(name.len() as u8);
            self.names.extend_from_slice(name);
            off as u32
        };
        let (kind_bits, aux) = match kind {
            Kind::Dir => {
                self.dirs.push(DirInfo::default());
                (0, (self.dirs.len() - 1) as u32)
            }
            Kind::File => (1, 0),
            Kind::Other => (2, u32::try_from(files).unwrap_or(u32::MAX)),
        };
        self.nodes.push(Node {
            size,
            name_kind: off | (kind_bits << KIND_SHIFT),
            aux,
        });
        id
    }

    fn dir(&self, id: u32) -> Option<&DirInfo> {
        let n = self.node(id);
        n.is_dir().then(|| &self.dirs[n.aux as usize])
    }

    fn dir_mut(&mut self, id: u32) -> &mut DirInfo {
        let aux = self.nodes[id as usize].aux;
        &mut self.dirs[aux as usize]
    }

    /// Files below an entry: 1 for a file, N for an aggregate, the subtree total for a
    /// folder (saturating at `u32::MAX`).
    pub fn files(&self, id: u32) -> u64 {
        let n = self.node(id);
        match n.kind() {
            Kind::Dir => u64::from(self.dirs[n.aux as usize].files),
            Kind::File => 1,
            Kind::Other => u64::from(n.aux),
        }
    }

    pub fn first_child(&self, id: u32) -> u32 {
        self.dir(id).map_or(0, |d| d.first_child)
    }

    pub fn child_count(&self, id: u32) -> u32 {
        self.dir(id).map_or(0, |d| d.child_count)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, id: u32) -> &Node {
        &self.nodes[id as usize]
    }

    pub fn children(&self, id: u32) -> Range<u32> {
        let first = self.first_child(id);
        first..first + self.child_count(id)
    }

    /// Children in stored order (largest first).
    pub fn child_slice(&self, id: u32) -> &[Node] {
        let r = self.children(id);
        &self.nodes[r.start as usize..r.end as usize]
    }

    pub fn name_bytes(&self, id: u32) -> &[u8] {
        name_at(&self.names, self.node(id).name_off())
    }

    /// Display name (lossy for non UTF-8 names). Aggregates have an empty name.
    pub fn name(&self, id: u32) -> Cow<'_, str> {
        String::from_utf8_lossy(self.name_bytes(id))
    }

    /// Rebuild the file system path of the last node of `chain` (root first). Aggregate
    /// nodes have no path of their own and resolve to their parent folder.
    pub fn path_of(&self, root: &Path, chain: &[u32]) -> PathBuf {
        let mut p = root.to_path_buf();
        for &id in chain.iter().skip(1) {
            if self.node(id).kind() != Kind::Other {
                p.push(OsStr::from_bytes(self.name_bytes(id)));
            }
        }
        p
    }

    /// Bytes used by the name pool.
    pub fn names_bytes(&self) -> usize {
        self.names.len()
    }

    /// Heap bytes held by the tree (nodes + names).
    pub fn heap_bytes(&self) -> usize {
        self.nodes.capacity() * std::mem::size_of::<Node>()
            + self.dirs.capacity() * std::mem::size_of::<DirInfo>()
            + self.names.capacity()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanStats {
    pub dirs: u64,
    pub files: u64,
    pub bytes: u64,
    /// Entries that could not be read (including permission denied).
    pub errors: u64,
    pub denied: u64,
    /// Folders on other file systems that were not entered.
    pub other_fs: u64,
    /// Extra hard links to already counted files (not counted again).
    pub hard_links: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub stats: ScanStats,
    /// Folder currently being read.
    pub current: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RootError {
    Io(String),
    NotADirectory,
}

pub struct ScanResult {
    pub tree: Tree,
    pub root: PathBuf,
    pub stats: ScanStats,
    /// Cancelled before completion: sizes below are a lower bound, not the truth.
    pub cancelled: bool,
    pub root_error: Option<RootError>,
    pub elapsed: Duration,
}

pub enum ScanEvent {
    Progress(Progress),
    Done(Box<ScanResult>),
}

struct Scanner<'a> {
    tree: Tree,
    root_dev: u64,
    cancel: &'a AtomicBool,
    cancelled: bool,
    /// Inode numbers of multi-link files on the root file system (the common case).
    seen: HashSet<u64>,
    seen_other_dev: HashSet<(u64, u64)>,
    stats: ScanStats,
    report: &'a mut dyn FnMut(Progress),
    last_report: Instant,
    root_error: Option<RootError>,
    since_tick: u32,
}

impl Scanner<'_> {
    fn note_error(&mut self, e: &io::Error) {
        self.stats.errors += 1;
        if e.kind() == io::ErrorKind::PermissionDenied {
            self.stats.denied += 1;
        }
    }

    /// `true` the first time a multi-link file is seen.
    fn first_link(&mut self, dev: u64, ino: u64) -> bool {
        if dev == self.root_dev {
            self.seen.insert(ino)
        } else {
            self.seen_other_dev.insert((dev, ino))
        }
    }

    fn stopped(&mut self) -> bool {
        if !self.cancelled && self.cancel.load(Ordering::Relaxed) {
            self.cancelled = true;
        }
        self.cancelled
    }

    fn tick(&mut self, path: &Path) {
        if self.last_report.elapsed() >= PROGRESS_INTERVAL {
            self.last_report = Instant::now();
            (self.report)(Progress {
                stats: self.stats.clone(),
                current: path.to_string_lossy().into_owned(),
            });
        }
    }

    fn scan_dir(&mut self, path: &Path, idx: u32) {
        self.stats.dirs += 1;
        self.tick(path);
        let entries = match fs::read_dir(path) {
            Ok(e) => e,
            Err(e) => {
                self.note_error(&e);
                if idx == Tree::ROOT {
                    self.root_error = Some(RootError::Io(e.to_string()));
                }
                return;
            }
        };
        let at_fs_root = path == Path::new("/");
        let mut subdirs: Vec<OsString> = Vec::new();
        let mut top: BinaryHeap<Reverse<(u64, Vec<u8>)>> = BinaryHeap::new();
        let (mut file_total, mut file_count) = (0u64, 0u64);
        let (mut other_size, mut other_count) = (0u64, 0u64);
        for entry in entries {
            self.since_tick += 1;
            if self.since_tick >= 512 {
                self.since_tick = 0;
                self.tick(path);
                if self.stopped() {
                    break;
                }
            }
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    self.note_error(&e);
                    continue;
                }
            };
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(e) => {
                    self.note_error(&e);
                    continue;
                }
            };
            let ft = meta.file_type();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if meta.dev() != self.root_dev {
                    self.stats.other_fs += 1;
                    continue;
                }
                let name = entry.file_name();
                if at_fs_root && VIRTUAL_DIRS.iter().any(|v| OsStr::new(v) == name) {
                    continue;
                }
                subdirs.push(name);
                continue;
            }
            if meta.nlink() > 1 && !self.first_link(meta.dev(), meta.ino()) {
                self.stats.hard_links += 1;
                continue;
            }
            let size = meta.len();
            self.stats.files += 1;
            self.stats.bytes += size;
            file_total += size;
            file_count += 1;
            let min = top.peek().map(|Reverse((s, _))| *s);
            match min {
                _ if top.len() < TOP_FILES => {
                    top.push(Reverse((size, entry.file_name().into_vec())));
                }
                Some(min) if size < min => {
                    other_size += size;
                    other_count += 1;
                }
                _ => {
                    if let Some(Reverse((s, _))) = top.pop() {
                        other_size += s;
                        other_count += 1;
                    }
                    top.push(Reverse((size, entry.file_name().into_vec())));
                }
            }
        }

        // Allocate the contiguous child block before descending.
        let first = u32::try_from(self.tree.nodes.len()).unwrap_or(u32::MAX);
        for name in &subdirs {
            self.tree.push(name.as_bytes(), Kind::Dir, 0, 0);
        }
        let mut kept = top.into_vec();
        kept.sort_unstable_by(|a, b| b.cmp(a));
        let kept_count = kept.len();
        for Reverse((size, name)) in kept {
            self.tree.push(&name, Kind::File, size, 1);
        }
        let has_other = other_count > 0;
        if has_other {
            self.tree.push(b"", Kind::Other, other_size, other_count);
        }
        let count = subdirs.len() + kept_count + usize::from(has_other);
        {
            let d = self.tree.dir_mut(idx);
            d.first_child = first;
            d.child_count = count as u32;
        }

        let mut size = file_total;
        let mut files = file_count;
        // The names now live in the tree; do not keep a second copy while descending.
        let sub_count = subdirs.len();
        drop(subdirs);
        for i in 0..sub_count {
            if self.stopped() {
                break;
            }
            let child = first + i as u32;
            let sub_path = path.join(OsStr::from_bytes(self.tree.name_bytes(child)));
            self.scan_dir(&sub_path, child);
            size += self.tree.nodes[child as usize].size;
            files += self.tree.files(child);
        }
        {
            self.tree.nodes[idx as usize].size = size;
            self.tree.dir_mut(idx).files = u32::try_from(files).unwrap_or(u32::MAX);
        }
        let Tree { nodes, names, .. } = &mut self.tree;
        let block = &mut nodes[first as usize..first as usize + count];
        let name_of = |n: &Node| name_at(names, n.name_off());
        block.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| name_of(a).cmp(name_of(b))));
    }
}

/// Scan `root` synchronously. `report` is called at most every ~50 ms.
pub fn scan_blocking(
    root: &Path,
    cancel: &AtomicBool,
    report: &mut dyn FnMut(Progress),
) -> ScanResult {
    let started = Instant::now();
    let mut tree = Tree::default();
    tree.push(root.as_os_str().as_bytes(), Kind::Dir, 0, 0);
    let mut scanner = Scanner {
        tree,
        root_dev: 0,
        cancel,
        cancelled: false,
        seen: HashSet::new(),
        seen_other_dev: HashSet::new(),
        stats: ScanStats::default(),
        report,
        last_report: started,
        root_error: None,
        since_tick: 0,
    };
    match fs::metadata(root) {
        Err(e) => scanner.root_error = Some(RootError::Io(e.to_string())),
        Ok(m) if !m.is_dir() => scanner.root_error = Some(RootError::NotADirectory),
        Ok(m) => {
            scanner.root_dev = m.dev();
            scanner.scan_dir(root, Tree::ROOT);
        }
    }
    let Scanner {
        tree,
        stats,
        cancelled,
        root_error,
        ..
    } = scanner;
    ScanResult {
        tree,
        root: root.to_path_buf(),
        stats,
        cancelled,
        root_error,
        elapsed: started.elapsed(),
    }
}

pub struct ScanHandle {
    cancel: Arc<AtomicBool>,
    rx: Receiver<ScanEvent>,
}

impl ScanHandle {
    pub fn spawn(root: PathBuf, ctx: eframe::egui::Context) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("ricesack-scan".into())
            .stack_size(64 << 20)
            .spawn(move || {
                let progress_tx = tx.clone();
                let progress_ctx = ctx.clone();
                let result = scan_blocking(&root, &flag, &mut |p| {
                    let _ = progress_tx.send(ScanEvent::Progress(p));
                    progress_ctx.request_repaint();
                });
                let _ = tx.send(ScanEvent::Done(Box::new(result)));
                ctx.request_repaint();
            });
        Self { cancel, rx }
    }

    pub fn try_recv(&self) -> Option<ScanEvent> {
        self.rx.try_recv().ok()
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Drop for ScanHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub fn format_size(bytes: u64, german: bool) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let s = if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / KB)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / MB)
    } else {
        format!("{:.2} GB", bytes as f64 / GB)
    };
    if german { s.replace('.', ",") } else { s }
}

/// Integer with thousands separators (`1,234` / `1.234`).
pub fn format_count(n: u64, german: bool) -> String {
    let digits = n.to_string();
    let sep = if german { '.' } else { ',' };
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// Exact byte count with thousands separators.
pub fn format_exact(bytes: u64, german: bool) -> String {
    format!("{} B", format_count(bytes, german))
}

pub fn format_percent(fraction: f64, german: bool) -> String {
    let s = if fraction > 0.0 && fraction < 0.001 {
        "<0.1 %".to_owned()
    } else {
        format!("{:.1} %", fraction * 100.0)
    };
    if german { s.replace('.', ",") } else { s }
}

/// Throwaway directories and a one-call scan (tests only).
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    pub struct TempDir(pub PathBuf);

    impl TempDir {
        pub fn new(tag: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir =
                std::env::temp_dir().join(format!("ricesack-{tag}-{}-{nanos}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub fn scan(dir: &Path) -> ScanResult {
        scan_blocking(dir, &AtomicBool::new(false), &mut |_| {})
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    fn names(t: &Tree, id: u32) -> Vec<String> {
        t.children(id).map(|c| t.name(c).into_owned()).collect()
    }

    #[test]
    fn scans_nested_sizes_and_skips_symlinks() {
        let d = TempDir::new("nested");
        fs::create_dir_all(d.0.join("sub")).unwrap();
        fs::write(d.0.join("a.bin"), vec![0u8; 100]).unwrap();
        fs::write(d.0.join("sub/b.bin"), vec![0u8; 250]).unwrap();
        std::os::unix::fs::symlink(d.0.join("a.bin"), d.0.join("link.bin")).unwrap();
        std::os::unix::fs::symlink(&d.0, d.0.join("loop")).unwrap();

        let r = scan(&d.0);
        let t = &r.tree;
        assert!(!r.cancelled && r.root_error.is_none());
        assert_eq!(t.node(0).size, 350);
        assert_eq!(t.files(0), 2);
        assert_eq!(r.stats.dirs, 2);
        assert_eq!(r.stats.files, 2);
        assert_eq!(r.stats.bytes, 350);
        assert_eq!(names(t, 0), ["sub", "a.bin"]);
    }

    #[test]
    fn folds_small_files_but_keeps_exact_totals() {
        let d = TempDir::new("fold");
        let n = TOP_FILES as u64 + 15;
        for i in 1..=n {
            fs::write(d.0.join(format!("f{i:03}")), vec![0u8; i as usize]).unwrap();
        }
        fs::create_dir(d.0.join("dir")).unwrap();
        let r = scan(&d.0);
        let t = &r.tree;
        let total: u64 = (1..=n).sum();
        assert_eq!(t.node(0).size, total);
        assert_eq!(t.files(0), n);
        let kids = t.child_slice(0);
        // 25 files + 1 aggregate + 1 empty sub-folder
        assert_eq!(kids.len(), TOP_FILES + 2);
        let other_id = t
            .children(0)
            .find(|&c| t.node(c).kind() == Kind::Other)
            .unwrap();
        let other = t.node(other_id);
        assert_eq!(t.files(other_id), 15);
        assert_eq!(other.size, (1..=15).sum::<u64>());
        let kept: Vec<u64> = kids
            .iter()
            .filter(|k| k.kind() == Kind::File)
            .map(|k| k.size)
            .collect();
        assert_eq!(kept.len(), TOP_FILES);
        assert!(kept.iter().all(|&s| s > 15), "largest files must be kept");
        let sum: u64 = kids.iter().map(|k| k.size).sum();
        assert_eq!(sum, total);
    }

    #[test]
    fn hard_links_count_once() {
        let d = TempDir::new("hard");
        fs::write(d.0.join("a"), vec![0u8; 500]).unwrap();
        fs::hard_link(d.0.join("a"), d.0.join("b")).unwrap();
        let r = scan(&d.0);
        assert_eq!(r.tree.node(0).size, 500);
        assert_eq!(r.tree.files(0), 1);
        assert_eq!(r.stats.hard_links, 1);
    }

    #[test]
    fn cancel_marks_result_partial() {
        let d = TempDir::new("cancel");
        for i in 0..20 {
            fs::create_dir_all(d.0.join(format!("d{i}"))).unwrap();
            fs::write(d.0.join(format!("d{i}/f")), vec![0u8; 10]).unwrap();
        }
        let flag = AtomicBool::new(true);
        let r = scan_blocking(&d.0, &flag, &mut |_| {});
        assert!(r.cancelled);
        assert!(r.tree.node(0).size < 200);
    }

    #[test]
    fn reports_root_errors_honestly() {
        let d = TempDir::new("rooterr");
        let r = scan(&d.0.join("missing"));
        assert!(matches!(r.root_error, Some(RootError::Io(_))));
        fs::write(d.0.join("file"), b"x").unwrap();
        let r = scan(&d.0.join("file"));
        assert_eq!(r.root_error, Some(RootError::NotADirectory));
    }

    #[test]
    fn unreadable_folder_is_counted_not_hidden() {
        use std::os::unix::fs::PermissionsExt;
        let d = TempDir::new("denied");
        fs::create_dir(d.0.join("locked")).unwrap();
        fs::write(d.0.join("locked/f"), b"abc").unwrap();
        fs::set_permissions(d.0.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
        let r = scan(&d.0);
        let readable_anyway = fs::read_dir(d.0.join("locked")).is_ok();
        fs::set_permissions(d.0.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();
        if !readable_anyway {
            assert_eq!(r.stats.denied, 1);
            assert_eq!(r.stats.errors, 1);
        }
    }

    #[test]
    fn path_reconstruction_follows_the_chain() {
        let d = TempDir::new("paths");
        fs::create_dir_all(d.0.join("a/b")).unwrap();
        fs::write(d.0.join("a/b/f.txt"), b"hello").unwrap();
        let r = scan(&d.0);
        let t = &r.tree;
        let a = t.children(0).next().unwrap();
        let b = t.children(a).next().unwrap();
        let f = t.children(b).next().unwrap();
        assert_eq!(t.name(f), "f.txt");
        assert_eq!(t.path_of(&r.root, &[0, a, b, f]), d.0.join("a/b/f.txt"));
        assert_eq!(t.path_of(&r.root, &[0]), d.0);
    }

    #[test]
    fn node_stays_compact() {
        assert_eq!(std::mem::size_of::<Node>(), 16);
    }

    #[test]
    fn formats() {
        assert_eq!(format_size(1024, false), "1.0 KB");
        assert_eq!(format_size(1024, true), "1,0 KB");
        assert_eq!(format_count(1_234_567, false), "1,234,567");
        assert_eq!(format_count(1_234_567, true), "1.234.567");
        assert_eq!(format_count(12, false), "12");
        assert_eq!(format_exact(1500, true), "1.500 B");
        assert_eq!(format_percent(0.125, true), "12,5 %");
        assert_eq!(format_percent(0.0004, true), "<0,1 %");
        assert_eq!(format_percent(0.0004, false), "<0.1 %");
        assert_eq!(format_percent(0.017, false), "1.7 %");
        assert_eq!(format_percent(0.017, true), "1,7 %");
        assert_eq!(format_percent(0.0, false), "0.0 %");
    }
}
