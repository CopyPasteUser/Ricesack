//! Non-symlink-following background directory scanner (cancellable on drop).
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
};

#[derive(Clone, Debug)]
pub struct DiskNode {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
    pub file_count: u64,
    pub children: Vec<DiskNode>,
}

impl DiskNode {
    pub fn node_at(&self, indices: &[usize]) -> Option<&DiskNode> {
        let mut cur = self;
        for &idx in indices {
            cur = cur.children.get(idx)?;
        }
        Some(cur)
    }
}

pub enum ScanEvent {
    Done(DiskNode),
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
        std::thread::spawn(move || {
            let tree = scan_dir(&root, &flag);
            if !flag.load(Ordering::Relaxed) {
                let _ = tx.send(ScanEvent::Done(tree));
                ctx.request_repaint();
            }
        });
        Self { cancel, rx }
    }

    pub fn try_recv(&self) -> Option<ScanEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for ScanHandle {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Recursively measure a directory tree without following symlinks.
pub fn scan_dir(path: &Path, cancel: &AtomicBool) -> DiskNode {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map_or_else(|| path.display().to_string(), str::to_owned);
    let Ok(meta) = fs::symlink_metadata(path) else {
        return DiskNode {
            name,
            path: path.to_path_buf(),
            size: 0,
            is_dir: false,
            file_count: 0,
            children: Vec::new(),
        };
    };
    if meta.file_type().is_symlink() {
        return DiskNode {
            name,
            path: path.to_path_buf(),
            size: 0,
            is_dir: false,
            file_count: 0,
            children: Vec::new(),
        };
    }
    if meta.is_file() {
        return DiskNode {
            name,
            path: path.to_path_buf(),
            size: meta.len(),
            is_dir: false,
            file_count: 1,
            children: Vec::new(),
        };
    }
    let mut children = Vec::new();
    let mut total_size = 0u64;
    let mut total_files = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let child_path = entry.path();
            let Ok(cmeta) = fs::symlink_metadata(&child_path) else {
                continue;
            };
            if cmeta.file_type().is_symlink() {
                continue;
            }
            let child = scan_dir(&child_path, cancel);
            total_size = total_size.saturating_add(child.size);
            total_files = total_files.saturating_add(child.file_count);
            children.push(child);
        }
    }
    children.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    DiskNode {
        name,
        path: path.to_path_buf(),
        size: total_size,
        is_dir: true,
        file_count: total_files,
        children,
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn scans_nested_sizes_and_skips_symlinks() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("ricesack-scan-{}-{nanos}", std::process::id()));
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.bin"), vec![0u8; 100]).unwrap();
        fs::write(dir.join("sub/b.bin"), vec![0u8; 250]).unwrap();
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(dir.join("a.bin"), dir.join("link.bin"));

        let tree = scan_dir(&dir, &AtomicBool::new(false));
        assert_eq!(tree.size, 350);
        assert_eq!(tree.file_count, 2);
        assert_eq!(tree.children[0].name, "sub");
        assert_eq!(tree.children[1].name, "a.bin");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn format_size_respects_locale() {
        assert_eq!(format_size(1024, false), "1.0 KB");
        assert_eq!(format_size(1024, true), "1,0 KB");
    }
}
