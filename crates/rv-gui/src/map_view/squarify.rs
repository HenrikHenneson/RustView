//! Dividing a rectangle into areas of given sizes that are as close to
//! squares as possible (Bruls, Huizing, van Wijk: "Squarified Treemaps").

use egui::{Rect, pos2};

/// One rectangle per size, in the same order. Works best with the largest
/// size first; sizes have to be positive.
pub(super) fn squarify(sizes: &[f32], rect: Rect) -> Vec<Rect> {
    let total: f32 = sizes.iter().sum();
    let mut out = Vec::with_capacity(sizes.len());
    if total <= 0.0 || !rect.is_positive() {
        return vec![Rect::from_min_size(rect.min, egui::Vec2::ZERO); sizes.len()];
    }
    let scale = rect.area() / total;
    let mut free = rect;
    let mut rest = sizes;
    while !rest.is_empty() {
        let side = free.width().min(free.height());
        let mut count = 1;
        while count < rest.len()
            && worst(&rest[..=count], scale, side) <= worst(&rest[..count], scale, side)
        {
            count += 1;
        }
        let (row, after) = rest.split_at(count);
        free = place(row, scale, free, &mut out);
        rest = after;
    }
    out
}

/// The most elongated aspect ratio if `row` is laid along `side`.
fn worst(row: &[f32], scale: f32, side: f32) -> f32 {
    let depth = row.iter().sum::<f32>() * scale / side;
    row.iter()
        .map(|size| {
            let length = size * scale / depth;
            (length / depth).max(depth / length)
        })
        .fold(0.0, f32::max)
}

/// Lays `row` along the shorter side of `free`; returns what is left.
fn place(row: &[f32], scale: f32, free: Rect, out: &mut Vec<Rect>) -> Rect {
    let wide = free.width() >= free.height();
    let side = free.width().min(free.height());
    let depth = row.iter().sum::<f32>() * scale / side.max(f32::EPSILON);
    let mut at = 0.0;
    for size in row {
        let length = size * scale / depth.max(f32::EPSILON);
        out.push(if wide {
            let min = pos2(free.left(), free.top() + at);
            Rect::from_min_max(min, pos2(free.left() + depth, min.y + length))
        } else {
            let min = pos2(free.left() + at, free.top());
            Rect::from_min_max(min, pos2(min.x + length, free.top() + depth))
        });
        at += length;
    }
    let mut left = free;
    if wide {
        left.min.x = (free.left() + depth).min(free.right());
    } else {
        left.min.y = (free.top() + depth).min(free.bottom());
    }
    left
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::*;

    #[test]
    fn areas_are_proportional_and_fill_the_rect() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(600.0, 400.0));
        let sizes = [6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0];
        let rects = squarify(&sizes, rect);
        assert_eq!(rects.len(), sizes.len());
        for (size, r) in sizes.iter().zip(&rects) {
            assert!((r.area() - size * 10_000.0).abs() < 50.0, "{r:?}");
            assert!(rect.expand(0.1).contains_rect(*r));
            let ratio = r.width() / r.height();
            assert!((0.3..3.4).contains(&ratio), "{ratio}");
        }
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                assert!(!a.shrink(0.1).intersects(b.shrink(0.1)));
            }
        }
    }

    #[test]
    fn nothing_and_no_room() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 0.0));
        assert!(squarify(&[], rect).is_empty());
        assert_eq!(squarify(&[1.0, 2.0], rect).len(), 2);
    }
}
