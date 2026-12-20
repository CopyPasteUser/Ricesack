//! Squarified treemap and multi-ring sunburst layout math (pure functions).
use crate::scan::DiskNode;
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
    pub path_indices: Vec<usize>,
    pub depth: usize,
    pub start_angle: f32,
    pub end_angle: f32,
    pub color_idx: usize,
}

pub fn build_sunburst(root: &DiskNode, max_depth: usize) -> Vec<SunburstArc> {
    if root.size == 0 || max_depth == 0 {
        return Vec::new();
    }
    let mut arcs = Vec::new();
    sunburst_rec(
        root,
        0.0,
        TAU,
        1,
        max_depth,
        &mut Vec::new(),
        None,
        &mut arcs,
    );
    arcs
}

#[allow(clippy::too_many_arguments)]
fn sunburst_rec(
    node: &DiskNode,
    start: f32,
    end: f32,
    depth: usize,
    max_depth: usize,
    prefix: &mut Vec<usize>,
    inherited_color: Option<usize>,
    out: &mut Vec<SunburstArc>,
) {
    let span = end - start;
    if node.size == 0 || span < 0.015 || depth > max_depth {
        return;
    }
    let mut cursor = start;
    for (idx, child) in node.children.iter().enumerate() {
        if child.size == 0 {
            continue;
        }
        let child_span = span * (child.size as f32 / node.size as f32);
        let child_end = cursor + child_span;
        if child_span >= 0.015 {
            let color_idx = inherited_color.unwrap_or(idx);
            prefix.push(idx);
            out.push(SunburstArc {
                path_indices: prefix.clone(),
                depth,
                start_angle: cursor,
                end_angle: child_end,
                color_idx,
            });
            if child.is_dir && depth < max_depth {
                sunburst_rec(
                    child,
                    cursor,
                    child_end,
                    depth + 1,
                    max_depth,
                    prefix,
                    Some(color_idx),
                    out,
                );
            }
            prefix.pop();
        }
        cursor = child_end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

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
    fn sunburst_depth_one_sums_to_tau() {
        let node = |name: &str, size: u64| DiskNode {
            name: name.into(),
            path: PathBuf::from(name),
            size,
            is_dir: false,
            file_count: 1,
            children: Vec::new(),
        };
        let root = DiskNode {
            name: "root".into(),
            path: PathBuf::from("/"),
            size: 100,
            is_dir: true,
            file_count: 3,
            children: vec![node("a", 50), node("b", 30), node("c", 20)],
        };
        let arcs = build_sunburst(&root, 2);
        let sum: f32 = arcs
            .iter()
            .filter(|a| a.depth == 1)
            .map(|a| a.end_angle - a.start_angle)
            .sum();
        assert!((sum - TAU).abs() < 1e-3);
    }
}
