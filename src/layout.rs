//! Squarified treemap and multi-ring sunburst layout math (pure functions).
use crate::scan::Tree;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreemapTile {
    pub index: usize,
    /// `[x, y, w, h]`
    pub rect: [f32; 4],
}

/// Lay out `sizes` (expected descending or arbitrary) inside `bounds = [x, y, w, h]`
/// using a slice-and-dice/squarified hybrid preserving area proportions.
pub fn squarify(sizes: &[u64], bounds: [f32; 4]) -> Vec<TreemapTile> {
    let items: Vec<(usize, f64)> = sizes
        .iter()
        .enumerate()
        .filter(|(_, s)| **s > 0)
        .map(|(i, s)| (i, *s as f64))
        .collect();
    let total: f64 = items.iter().map(|(_, s)| *s).sum();
    if items.is_empty() || total <= 0.0 || bounds[2] <= 0.0 || bounds[3] <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(items.len());
    squarify_rec(&items, bounds, &mut out);
    out
}

fn squarify_rec(items: &[(usize, f64)], bounds: [f32; 4], out: &mut Vec<TreemapTile>) {
    let [x, y, w, h] = bounds;
    if items.is_empty() || w <= 0.5 || h <= 0.5 {
        return;
    }
    if items.len() == 1 {
        out.push(TreemapTile {
            index: items[0].0,
            rect: bounds,
        });
        return;
    }
    let total: f64 = items.iter().map(|(_, s)| *s).sum();
    if total <= 0.0 {
        return;
    }
    // Split near half the weight for well-proportioned rectangles.
    let mut acc = 0.0;
    let mut split = 1usize;
    for (i, (_, s)) in items.iter().enumerate() {
        acc += *s;
        if acc >= total * 0.45 && i + 1 < items.len() {
            split = i + 1;
            break;
        }
    }
    let first_sum: f64 = items[..split].iter().map(|(_, s)| *s).sum();
    let frac = (first_sum / total).clamp(0.0, 1.0) as f32;
    if w >= h {
        let w1 = w * frac;
        squarify_rec(&items[..split], [x, y, w1, h], out);
        squarify_rec(&items[split..], [x + w1, y, w - w1, h], out);
    } else {
        let h1 = h * frac;
        squarify_rec(&items[..split], [x, y, w, h1], out);
        squarify_rec(&items[split..], [x, y + h1, w, h - h1], out);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SunburstArc {
    /// Arena index of the node this arc represents.
    pub node: u32,
    /// Index of the parent arc in the same list (`u32::MAX` for the first ring).
    pub parent_arc: u32,
    pub depth: usize,
    pub start_angle: f32,
    pub end_angle: f32,
    pub color_idx: usize,
}

pub const NO_PARENT: u32 = u32::MAX;

/// Arena indices from the folder the sunburst was built for (excluded) down to arc `at`.
pub fn arc_chain(arcs: &[SunburstArc], at: usize) -> Vec<u32> {
    let mut chain = Vec::new();
    let mut cur = at as u32;
    while cur != NO_PARENT {
        let a = &arcs[cur as usize];
        chain.push(a.node);
        cur = a.parent_arc;
    }
    chain.reverse();
    chain
}

pub fn build_sunburst(tree: &Tree, root: u32, max_depth: usize) -> Vec<SunburstArc> {
    if tree.node(root).size == 0 || max_depth == 0 {
        return Vec::new();
    }
    let mut arcs = Vec::new();
    sunburst_rec(
        tree, root, 0.0, TAU, 1, max_depth, NO_PARENT, None, &mut arcs,
    );
    arcs
}

#[allow(clippy::too_many_arguments)]
fn sunburst_rec(
    tree: &Tree,
    id: u32,
    start: f32,
    end: f32,
    depth: usize,
    max_depth: usize,
    parent_arc: u32,
    inherited_color: Option<usize>,
    out: &mut Vec<SunburstArc>,
) {
    let node = tree.node(id);
    let span = end - start;
    if node.size == 0 || span < 0.015 || depth > max_depth {
        return;
    }
    let mut cursor = start;
    for (pos, child_id) in tree.children(id).enumerate() {
        let child = tree.node(child_id);
        if child.size == 0 {
            continue;
        }
        let child_span = span * (child.size as f32 / node.size as f32);
        let child_end = cursor + child_span;
        if child_span >= 0.015 {
            let color_idx = inherited_color.unwrap_or(pos);
            let me = out.len() as u32;
            out.push(SunburstArc {
                node: child_id,
                parent_arc,
                depth,
                start_angle: cursor,
                end_angle: child_end,
                color_idx,
            });
            if child.is_dir() && depth < max_depth {
                sunburst_rec(
                    tree,
                    child_id,
                    cursor,
                    child_end,
                    depth + 1,
                    max_depth,
                    me,
                    Some(color_idx),
                    out,
                );
            }
        }
        cursor = child_end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::testing::{TempDir, scan};
    use std::fs;

    #[test]
    fn treemap_tiles_stay_in_bounds_and_preserve_ratios() {
        let tiles = squarify(&[60, 30, 10], [0.0, 0.0, 100.0, 50.0]);
        assert_eq!(tiles.len(), 3);
        let total_area: f32 = tiles.iter().map(|t| t.rect[2] * t.rect[3]).sum();
        assert!((total_area - 5000.0).abs() < 1.0);
        for t in &tiles {
            assert!(t.rect[0] >= -0.01 && t.rect[1] >= -0.01);
            assert!(t.rect[0] + t.rect[2] <= 100.01 && t.rect[1] + t.rect[3] <= 50.01);
        }
    }

    #[test]
    fn sunburst_depth_one_sums_to_tau_and_chains_resolve() {
        let d = TempDir::new("sun");
        fs::write(d.0.join("a"), vec![0u8; 50]).unwrap();
        fs::write(d.0.join("b"), vec![0u8; 30]).unwrap();
        fs::create_dir(d.0.join("c")).unwrap();
        fs::write(d.0.join("c/x"), vec![0u8; 20]).unwrap();
        let r = scan(&d.0);
        let arcs = build_sunburst(&r.tree, 0, 2);
        let sum: f32 = arcs
            .iter()
            .filter(|a| a.depth == 1)
            .map(|a| a.end_angle - a.start_angle)
            .sum();
        assert!((sum - TAU).abs() < 1e-3);
        let deep = arcs.iter().position(|a| a.depth == 2).unwrap();
        let chain = arc_chain(&arcs, deep);
        assert_eq!(chain.len(), 2);
        assert_eq!(r.tree.name(chain[0]), "c");
        assert_eq!(r.tree.name(chain[1]), "x");
    }
}
