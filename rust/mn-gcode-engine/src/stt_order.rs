//! `[INV_STT_PREVIEW_GCODE_001]` STT cut-order assignment (Rank 1 -> Rank 2 -> Rank 3 + H-RROIS Outside-In).

#![forbid(unsafe_code)]

use mn_nesting_engine::types::{PlacementOutput, SheetOutput};

#[derive(Debug, Clone)]
pub struct OrderedPlacement {
    pub stt: usize,
    pub placement_idx: usize,
    pub sort_rank: u8,
    pub is_single: bool,
    pub part_name: String,
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

#[derive(Debug, Clone)]
struct RankedItem {
    placement_idx: usize,
    sort_rank: u8,
    is_single: bool,
    part_name: String,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl RankedItem {
    fn w(&self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }
    fn h(&self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }
}

fn placement_sheet_bounds(p: &PlacementOutput) -> [f64; 4] {
    if p.contour.is_empty() {
        let w = p.packed_width.max(p.width).max(0.0);
        let h = p.packed_height.max(p.height).max(0.0);
        return [p.x, p.y, p.x + w, p.y + h];
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pt in &p.contour {
        let sx = p.x + pt[0];
        let sy = p.y + pt[1];
        min_x = min_x.min(sx);
        min_y = min_y.min(sy);
        max_x = max_x.max(sx);
        max_y = max_y.max(sy);
    }
    if !min_x.is_finite() {
        [p.x, p.y, p.x + p.packed_width, p.y + p.packed_height]
    } else {
        [min_x, min_y, max_x, max_y]
    }
}

fn sort_column_cluster(items: &mut [RankedItem], board_w: f64, board_h: f64, right_side: bool) {
    if items.len() <= 1 {
        return;
    }

    // Group into vertical columns using 40mm anchor tolerance
    if right_side {
        items.sort_by(|a, b| {
            b.max_x
                .partial_cmp(&a.max_x)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    } else {
        items.sort_by(|a, b| {
            a.min_x
                .partial_cmp(&b.min_x)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    let mut cols: Vec<Vec<RankedItem>> = Vec::new();
    for item in items.iter().cloned() {
        let anchor = if right_side { item.max_x } else { item.min_x };
        let matched = cols.iter_mut().find(|col| {
            let ref_x = if right_side { col[0].max_x } else { col[0].min_x };
            (anchor - ref_x).abs() <= 40.0
        });
        if let Some(col) = matched {
            col.push(item);
        } else {
            cols.push(vec![item]);
        }
    }

    let mut out = Vec::with_capacity(items.len());
    for mut col in cols {
        let mut col_min_y = f64::INFINITY;
        let mut col_max_y = f64::NEG_INFINITY;
        for c in &col {
            col_min_y = col_min_y.min(c.min_y);
            col_max_y = col_max_y.max(c.max_y);
        }
        let top_gap = (board_h - col_max_y).max(0.0);
        let bottom_gap = col_min_y.max(0.0);
        let top_anchored = top_gap <= bottom_gap.min(80.0);

        col.sort_by(|a, b| {
            if top_anchored {
                b.max_y
                    .partial_cmp(&a.max_y)
                    .unwrap_or(std::cmp::Ordering::Equal)
            } else {
                a.min_y
                    .partial_cmp(&b.min_y)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }
            .then_with(|| {
                if right_side {
                    b.max_x.partial_cmp(&a.max_x)
                } else {
                    a.min_x.partial_cmp(&b.min_x)
                }
                .unwrap_or(std::cmp::Ordering::Equal)
            })
        });
        out.extend(col);
    }

    let _ = board_w;
    items.clone_from_slice(&out);
}

fn order_rank_tier(tier: Vec<RankedItem>, board_w: f64, board_h: f64) -> Vec<RankedItem> {
    if tier.len() <= 1 {
        return tier;
    }
    let mut left_cluster = Vec::new();
    let mut right_cluster = Vec::new();
    let mut mid_cluster = Vec::new();

    for item in tier {
        let left_gap = item.min_x.max(0.0);
        let right_gap = (board_w - item.max_x).max(0.0);
        let w = item.w();
        let h = item.h();

        // `[INV_STT_PREVIEW_GCODE_001]` Rule 3: midCluster barrier for long horizontal bars
        if w >= 800.0 && h <= 250.0 {
            if left_gap > 35.0 && right_gap > 35.0 {
                mid_cluster.push(item);
            } else if left_gap <= 35.0 {
                left_cluster.push(item);
            } else {
                right_cluster.push(item);
            }
        } else if left_gap > board_w * 0.28 && right_gap > board_w * 0.28 {
            mid_cluster.push(item);
        } else if left_gap <= right_gap {
            left_cluster.push(item);
        } else {
            right_cluster.push(item);
        }
    }

    sort_column_cluster(&mut left_cluster, board_w, board_h, false);
    sort_column_cluster(&mut right_cluster, board_w, board_h, true);
    sort_column_cluster(&mut mid_cluster, board_w, board_h, false);

    let mut out =
        Vec::with_capacity(left_cluster.len() + right_cluster.len() + mid_cluster.len());
    out.extend(left_cluster);
    out.extend(right_cluster);
    out.extend(mid_cluster);
    out
}

/// Assigns 1-based STT cut order per `[INV_STT_PREVIEW_GCODE_001]`:
/// Rank 1 (small parts) -> Rank 2 (standard parts) -> Rank 3 (large >= 1000mm panels),
/// scanning outside-in with top-anchored column awareness.
pub fn assign_sheet_stt_orders(
    sheet: &SheetOutput,
    board_w: f64,
    board_h: f64,
    small_part_threshold: f64,
) -> Vec<OrderedPlacement> {
    let mut rank1 = Vec::new();
    let mut rank2 = Vec::new();
    let mut rank3 = Vec::new();

    // Value = 0 Rule: small_part_threshold <= 0 disables Rank 1 promotion completely.
    let small_enabled = small_part_threshold > 0.0;

    for (idx, p) in sheet.placements.iter().enumerate() {
        let [min_x, min_y, max_x, max_y] = placement_sheet_bounds(p);
        let w = (max_x - min_x).max(0.0);
        let h = (max_y - min_y).max(0.0);
        let short_side = w.min(h);
        let long_side = w.max(h);
        let part_name = p
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| p.id.clone());

        let is_small = small_enabled && (p.small_part == Some(true) || short_side <= 120.5);
        let (sort_rank, is_single) = if is_small {
            (1u8, true)
        } else if long_side >= 1000.0 && short_side >= 400.0 {
            (3u8, false)
        } else {
            (2u8, false)
        };

        let item = RankedItem {
            placement_idx: idx,
            sort_rank,
            is_single,
            part_name,
            min_x,
            min_y,
            max_x,
            max_y,
        };
        match sort_rank {
            1 => rank1.push(item),
            3 => rank3.push(item),
            _ => rank2.push(item),
        }
    }

    let mut ordered = Vec::with_capacity(sheet.placements.len());
    ordered.extend(order_rank_tier(rank1, board_w, board_h));
    ordered.extend(order_rank_tier(rank2, board_w, board_h));
    ordered.extend(order_rank_tier(rank3, board_w, board_h));

    ordered
        .into_iter()
        .enumerate()
        .map(|(i, it)| OrderedPlacement {
            stt: i + 1,
            placement_idx: it.placement_idx,
            sort_rank: it.sort_rank,
            is_single: it.is_single,
            part_name: it.part_name,
            min_x: it.min_x,
            min_y: it.min_y,
            max_x: it.max_x,
            max_y: it.max_y,
        })
        .collect()
}
