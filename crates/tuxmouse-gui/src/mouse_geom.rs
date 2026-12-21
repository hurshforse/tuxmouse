//! Geometry of the Redragon M811 illustration: the single source of truth
//! for both views (outlines, decorations and the 16 button hotspots), in
//! design units of 100 x 140 per view. QML draws it with QtQuick.Shapes from
//! the SVG path strings produced here ([`illustration_json`]) and hit-tests
//! each hotspot on its own fill; [`hit`] mirrors that test for unit tests.
//!
//! Top view: front at the top, a right-handed MMO body with a thumb-rest
//! wing on the left. Side view: the left side, front at the left, with the
//! two thumb buttons and the 4 x 2 number grid.

use serde_json::{Value, json};

pub const WIDTH: f64 = 100.0;
pub const HEIGHT: f64 = 140.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Top,
    Side,
}

impl View {
    pub fn id(self) -> &'static str {
        match self {
            View::Top => "top",
            View::Side => "side",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Poly(Vec<(f64, f64)>),
    /// Rounded rectangle `x0, y0, x1, y1, radius`.
    Rect(f64, f64, f64, f64, f64),
}

impl Shape {
    /// SVG path in design units.
    pub fn svg(&self) -> String {
        match self {
            Shape::Poly(pts) => poly_path(pts),
            Shape::Rect(x0, y0, x1, y1, r) => rounded_rect(*x0, *y0, *x1, *y1, *r),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn contains(&self, (x, y): (f64, f64)) -> bool {
        match self {
            Shape::Poly(pts) => point_in_poly(pts, (x, y)),
            Shape::Rect(x0, y0, x1, y1, r) => {
                if x < *x0 || x > *x1 || y < *y0 || y > *y1 {
                    return false;
                }
                // Outside a rounded corner?
                let cx = x.clamp(x0 + r, x1 - r);
                let cy = y.clamp(y0 + r, y1 - r);
                (x - cx).powi(2) + (y - cy).powi(2) <= r * r + 1e-9
            }
        }
    }

    /// Area centroid (shoelace formula for polygons).
    pub fn centroid(&self) -> (f64, f64) {
        match self {
            Shape::Rect(x0, y0, x1, y1, _) => ((x0 + x1) / 2.0, (y0 + y1) / 2.0),
            Shape::Poly(pts) => {
                let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0);
                for i in 0..pts.len() {
                    let (x0, y0) = pts[i];
                    let (x1, y1) = pts[(i + 1) % pts.len()];
                    let cross = x0 * y1 - x1 * y0;
                    a += cross;
                    cx += (x0 + x1) * cross;
                    cy += (y0 + y1) * cross;
                }
                a *= 0.5;
                (cx / (6.0 * a), cy / (6.0 * a))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hotspot {
    pub slot: usize,
    pub view: View,
    /// Short label for lists ("L", "1", "+", ...).
    pub badge: &'static str,
    pub shape: Shape,
    /// Drawn outside the body (the underside Mode button).
    pub detached: bool,
}

fn hs(slot: usize, view: View, badge: &'static str, shape: Shape) -> Hotspot {
    Hotspot {
        slot,
        view,
        badge,
        shape,
        detached: false,
    }
}

/// Side-grid key `n` (1..=8) -> button slot.
pub fn grid_slot(n: usize) -> usize {
    7 + n
}

/// Side-grid key `n` (1..=8) -> (column 0..4, top row?). Keys are numbered
/// in vertical pairs from front to rear: column 1 holds 2 over 1, etc.
pub fn grid_cell(n: usize) -> (usize, bool) {
    ((n - 1) / 2, n % 2 == 0)
}

const GRID_X: [f64; 4] = [24.0, 33.0, 44.0, 53.0];
const GRID_W: f64 = 8.0;
const GRID_TOP: (f64, f64) = (63.0, 74.0);
const GRID_BOTTOM: (f64, f64) = (75.0, 86.0);
const GRID_BADGES: [&str; 8] = ["1", "2", "3", "4", "5", "6", "7", "8"];

/// Rectangle of side-grid key `n`.
pub fn grid_rect(n: usize) -> Shape {
    let (col, top) = grid_cell(n);
    let (y0, y1) = if top { GRID_TOP } else { GRID_BOTTOM };
    let x0 = GRID_X[col];
    Shape::Rect(x0, y0, x0 + GRID_W, y1, 1.6)
}

/// All 16 hotspots (exactly one per slot).
pub fn hotspots() -> Vec<Hotspot> {
    use View::*;
    let mut v = vec![
        hs(
            0,
            Top,
            "L",
            Shape::Poly(vec![
                (29.0, 7.0),
                (50.6, 6.0),
                (50.6, 61.0),
                (46.0, 63.0),
                (42.0, 68.0),
                (24.0, 68.0),
                (22.0, 40.0),
                (25.0, 15.0),
            ]),
        ),
        hs(
            1,
            Top,
            "R",
            Shape::Poly(vec![
                (62.7, 6.0),
                (80.0, 6.0),
                (84.0, 20.0),
                (86.0, 45.0),
                (85.0, 71.0),
                (66.0, 71.0),
                (62.7, 61.0),
            ]),
        ),
        hs(2, Top, "W", Shape::Rect(53.6, 9.6, 59.7, 28.0, 3.0)),
        hs(3, Side, "B", Shape::Rect(41.0, 46.0, 62.0, 59.0, 3.0)),
        hs(4, Side, "F", Shape::Rect(23.0, 46.0, 40.0, 59.0, 3.0)),
        hs(5, Top, "+", Shape::Rect(52.8, 31.7, 60.1, 42.8, 1.4)),
        hs(6, Top, "−", Shape::Rect(52.8, 44.0, 60.1, 55.7, 1.4)),
        Hotspot {
            detached: true,
            ..hs(7, Top, "M", Shape::Rect(2.0, 126.0, 22.0, 135.0, 2.5))
        },
    ];
    for n in 1..=8 {
        v.push(hs(grid_slot(n), Side, GRID_BADGES[n - 1], grid_rect(n)));
    }
    v
}

/// The hotspot under `p` in `view`, if any (what QML's per-hotspot
/// `containsMode: Shape.FillContains` hit-testing yields).
#[cfg_attr(not(test), allow(dead_code))]
pub fn hit(view: View, p: (f64, f64)) -> Option<usize> {
    hotspots()
        .into_iter()
        .find(|h| h.view == view && h.shape.contains(p))
        .map(|h| h.slot)
}

// ---------------------------------------------------------------------------
// Outlines and decorations
// ---------------------------------------------------------------------------

const TOP_OUTLINE: &[(f64, f64)] = &[
    (29.0, 7.0),
    (55.0, 3.0),
    (81.0, 7.0),
    (85.0, 25.0),
    (86.0, 45.0),
    (92.0, 62.0),
    (92.0, 84.0),
    (86.0, 100.0),
    (78.0, 122.0),
    (60.0, 136.0),
    (48.0, 136.0),
    (36.0, 128.0),
    (31.0, 118.0),
    (20.0, 108.0),
    (12.0, 96.0),
    (9.0, 80.0),
    (9.0, 60.0),
    (12.0, 52.0),
    (20.0, 48.0),
    (23.0, 40.0),
    (24.0, 20.0),
];

const SIDE_ARC: &[(f64, f64)] = &[
    (4.0, 58.0),
    (20.0, 40.0),
    (50.0, 30.0),
    (75.0, 32.0),
    (92.0, 48.0),
    (97.0, 75.0),
    (93.0, 105.0),
    (85.0, 128.0),
];

fn f(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn poly_path(pts: &[(f64, f64)]) -> String {
    let mut s = String::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        s.push_str(if i == 0 { "M " } else { " L " });
        s.push_str(&format!("{} {}", f(*x), f(*y)));
    }
    s.push_str(" Z");
    s
}

fn rounded_rect(x0: f64, y0: f64, x1: f64, y1: f64, r: f64) -> String {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    format!(
        "M {a} {y0} L {b} {y0} Q {x1} {y0} {x1} {c} L {x1} {d} Q {x1} {y1} {b} {y1} \
         L {a} {y1} Q {x0} {y1} {x0} {d} L {x0} {c} Q {x0} {y0} {a} {y0} Z",
        a = f(x0 + r),
        b = f(x1 - r),
        c = f(y0 + r),
        d = f(y1 - r),
        x0 = f(x0),
        y0 = f(y0),
        x1 = f(x1),
        y1 = f(y1),
    )
}

/// Cubic segments of a Catmull-Rom spline through `pts` (closed or open).
fn spline_segments(pts: &[(f64, f64)], closed: bool) -> String {
    let n = pts.len();
    let at = |i: isize| -> (f64, f64) {
        if closed {
            pts[i.rem_euclid(n as isize) as usize]
        } else {
            pts[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let segs = if closed { n } else { n - 1 };
    let mut s = String::new();
    for i in 0..segs as isize {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
        let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
        s.push_str(&format!(
            " C {} {} {} {} {} {}",
            f(c1.0),
            f(c1.1),
            f(c2.0),
            f(c2.1),
            f(p2.0),
            f(p2.1)
        ));
    }
    s
}

fn smooth_closed(pts: &[(f64, f64)]) -> String {
    format!(
        "M {} {}{} Z",
        f(pts[0].0),
        f(pts[0].1),
        spline_segments(pts, true)
    )
}

fn top_outline() -> String {
    smooth_closed(TOP_OUTLINE)
}

fn side_outline() -> String {
    // Smooth back/top arc, flat base, rounded nose back to the start.
    format!(
        "M {} {}{} L 12 128 C 7 122 5 110 5 100 C 4.5 84 3.5 70 4 58 Z",
        f(SIDE_ARC[0].0),
        f(SIDE_ARC[0].1),
        spline_segments(SIDE_ARC, false)
    )
}

/// The wheel seen from the side: only a thin slice of it rises above the
/// front of the body's top edge. Returns (filled slice, its outer edge as
/// an open arc for the DPI-coloured ring).
fn wheel_peek() -> (String, String) {
    // Point on the side outline (first SIDE_ARC segment, just past (20, 40))
    // and the outline's direction there; `n` points out of the body.
    let p = (21.17, 39.27);
    let len = (46.0f64).hypot(-28.0);
    let t = (46.0 / len, -28.0 / len);
    let n = (t.1, -t.0);
    // Wheel radius, how far it rises above the outline and how deep the
    // slice's base sits inside the body (so its ends never float).
    let (r, rise, sink): (f64, f64, f64) = (9.0, 2.0, 0.7);
    let half = (r * r - (r - rise - sink).powi(2)).sqrt();
    let e1 = (p.0 - t.0 * half - n.0 * sink, p.1 - t.1 * half - n.1 * sink);
    let e2 = (p.0 + t.0 * half - n.0 * sink, p.1 + t.1 * half - n.1 * sink);
    let arc = format!(
        "M {} {} A {r} {r} 0 0 1 {} {}",
        f(e1.0),
        f(e1.1),
        f(e2.0),
        f(e2.1)
    );
    (format!("{arc} Z"), arc)
}

/// Decorative (non-interactive) parts. `kind` selects the colour in QML.
fn decorations() -> Vec<(View, &'static str, String)> {
    use View::*;
    let mut d = vec![
        // Top view.
        (
            Top,
            "ridge",
            smooth_closed(&[
                (23.4, 30.0),
                (22.6, 42.0),
                (19.0, 50.0),
                (14.0, 56.0),
                (13.0, 70.0),
                (14.5, 86.0),
                (18.5, 84.0),
                (19.5, 68.0),
                (21.5, 54.0),
                (24.6, 42.0),
                (25.0, 31.0),
            ]),
        ),
        (Top, "channel", rounded_rect(50.6, 6.0, 62.7, 61.0, 2.0)),
        (Top, "ring", rounded_rect(52.4, 8.4, 60.9, 29.2, 3.6)),
        (
            Top,
            "seam",
            "M 24 68 L 42 68 L 46 63 L 50.6 61 L 62.7 61 L 66 71 L 85 71".into(),
        ),
        (
            Top,
            "emblem",
            // Neutral stylised shield with two wings (not the vendor logo).
            "M 54 98 L 59.5 100.5 L 58.8 107.5 Q 57.6 112.6 54 115 Q 50.4 112.6 49.2 107.5 \
             L 48.5 100.5 Z M 47.6 102 L 44 103.5 L 45.2 106.5 L 48.2 106 Z \
             M 60.4 102 L 64 103.5 L 62.8 106.5 L 59.8 106 Z"
                .into(),
        ),
        // Side view.
        (Side, "wheel", wheel_peek().0),
        (Side, "ring", wheel_peek().1),
        (
            Side,
            "seam",
            "M 6 56 C 14 46 26 40 38 37 C 52 34 64 34 74 36".into(),
        ),
        (Side, "bezel", rounded_rect(21.0, 43.0, 65.0, 89.0, 6.0)),
        (
            Side,
            "rest",
            smooth_closed(&[(22.0, 92.0), (62.0, 90.0), (70.0, 112.0), (30.0, 118.0)]),
        ),
        (
            Side,
            "glow",
            poly_path(&[(60.0, 126.2), (85.2, 105.6), (86.2, 106.8), (61.0, 127.4)]),
        ),
        (
            Side,
            "gloss",
            "M 43.5 48.5 L 59.5 48.5".into(), // highlight on the glossy Back button
        ),
    ];
    // Wheel tread chevrons (top view).
    let mut y = 12.0;
    while y < 26.5 {
        d.push((
            Top,
            "tread",
            format!(
                "M 54.6 {} L 56.65 {} L 58.7 {}",
                f(y + 1.6),
                f(y),
                f(y + 1.6)
            ),
        ));
        y += 2.6;
    }
    // Texture dots on the Forward button (side view).
    for row in 0..3 {
        for col in 0..5 {
            let (cx, cy) = (26.0 + col as f64 * 2.8, 49.5 + row as f64 * 3.0);
            d.push((
                Side,
                "texture",
                format!(
                    "M {} {} a 0.55 0.55 0 1 0 1.1 0 a 0.55 0.55 0 1 0 -1.1 0 Z",
                    f(cx - 0.55),
                    f(cy)
                ),
            ));
        }
    }
    d
}

/// Text labels drawn on the illustration (key numbers glow with the lighting).
fn labels() -> Vec<(View, f64, f64, &'static str, &'static str)> {
    let mut v = vec![
        (View::Top, 56.45, 37.25, "+", "dpi"),
        (View::Top, 56.45, 49.85, "−", "dpi"),
        (View::Top, 12.0, 130.5, "Mode", "chip"),
    ];
    for n in 1..=8 {
        let (cx, cy) = grid_rect(n).centroid();
        v.push((View::Side, cx, cy, GRID_BADGES[n - 1], "key"));
    }
    v
}

/// Everything QML needs to draw both views.
pub fn illustration_json() -> Value {
    let views = |v: View| {
        json!({
            "outline": if v == View::Top { top_outline() } else { side_outline() },
            "decor": decorations()
                .into_iter()
                .filter(|d| d.0 == v)
                .map(|(_, kind, path)| json!({"kind": kind, "path": path}))
                .collect::<Vec<_>>(),
            "labels": labels()
                .into_iter()
                .filter(|l| l.0 == v)
                .map(|(_, x, y, text, kind)| json!({"x": x, "y": y, "text": text, "kind": kind}))
                .collect::<Vec<_>>(),
        })
    };
    json!({
        "width": WIDTH,
        "height": HEIGHT,
        "top": views(View::Top),
        "side": views(View::Side),
        "hotspots": hotspots()
            .into_iter()
            .map(|h| {
                let (cx, cy) = h.shape.centroid();
                json!({
                    "slot": h.slot,
                    "view": h.view.id(),
                    "badge": h.badge,
                    "path": h.shape.svg(),
                    "cx": cx,
                    "cy": cy,
                    "detached": h.detached,
                })
            })
            .collect::<Vec<_>>(),
    })
}

/// Badge of a slot ("?" if unknown).
pub fn badge(slot: usize) -> &'static str {
    hotspots()
        .into_iter()
        .find(|h| h.slot == slot)
        .map(|h| h.badge)
        .unwrap_or("?")
}

#[cfg_attr(not(test), allow(dead_code))]
fn point_in_poly(pts: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slot_has_exactly_one_hotspot() {
        let hs = hotspots();
        for slot in 0..16 {
            assert_eq!(
                hs.iter().filter(|h| h.slot == slot).count(),
                1,
                "slot {slot}"
            );
        }
        assert_eq!(hs.len(), 16);
    }

    #[test]
    fn each_centroid_hits_its_own_hotspot() {
        for h in hotspots() {
            let c = h.shape.centroid();
            assert!(h.shape.contains(c), "slot {} centroid {c:?}", h.slot);
            assert_eq!(hit(h.view, c), Some(h.slot), "slot {} overlaps", h.slot);
            // No hotspot of the same view contains another's centroid.
            for o in hotspots()
                .iter()
                .filter(|o| o.view == h.view && o.slot != h.slot)
            {
                assert!(!o.shape.contains(c), "{} covers {}", o.slot, h.slot);
            }
        }
    }

    #[test]
    fn side_grid_is_numbered_in_vertical_pairs() {
        // key n -> slot 7 + n; column 1 = 2 over 1, column 2 = 4 over 3, ...
        assert_eq!(grid_slot(1), 8);
        assert_eq!(grid_slot(8), 15);
        assert_eq!(grid_cell(1), (0, false));
        assert_eq!(grid_cell(2), (0, true));
        assert_eq!(grid_cell(3), (1, false));
        assert_eq!(grid_cell(4), (1, true));
        assert_eq!(grid_cell(7), (3, false));
        assert_eq!(grid_cell(8), (3, true));
        assert_eq!(hit(View::Side, (28.0, 68.0)), Some(grid_slot(2)));
        assert_eq!(hit(View::Side, (28.0, 80.0)), Some(grid_slot(1)));
        assert_eq!(hit(View::Side, (57.0, 68.0)), Some(grid_slot(8)));
        assert_eq!(hit(View::Side, (57.0, 80.0)), Some(grid_slot(7)));
        // Thumb buttons: Forward (4) in front of Back (3).
        assert_eq!(hit(View::Side, (30.0, 52.0)), Some(4));
        assert_eq!(hit(View::Side, (55.0, 52.0)), Some(3));
    }

    #[test]
    fn top_view_buttons_are_where_the_photos_show_them() {
        assert_eq!(hit(View::Top, (40.0, 30.0)), Some(0));
        assert_eq!(hit(View::Top, (75.0, 30.0)), Some(1));
        assert_eq!(hit(View::Top, (56.6, 20.0)), Some(2));
        assert_eq!(hit(View::Top, (56.5, 37.0)), Some(5));
        assert_eq!(hit(View::Top, (56.5, 50.0)), Some(6));
        assert_eq!(hit(View::Top, (12.0, 130.0)), Some(7));
        assert_eq!(
            hit(View::Top, (54.0, 107.0)),
            None,
            "palm/logo is not a button"
        );
        assert_eq!(
            hit(View::Top, (56.5, 43.4)),
            None,
            "gap between DPI buttons"
        );
        // Rounded corners are outside.
        assert_eq!(hit(View::Top, (53.65, 9.65)), None);
    }

    #[test]
    fn paths_are_well_formed() {
        let j = illustration_json();
        for v in ["top", "side"] {
            let o = j[v]["outline"].as_str().unwrap();
            assert!(o.starts_with("M ") && o.ends_with('Z'), "{o}");
            assert!(!o.contains("NaN"));
        }
        assert_eq!(j["hotspots"].as_array().unwrap().len(), 16);
        assert_eq!(badge(9), "2");
        assert_eq!(badge(99), "?");
        assert_eq!(f(1.50), "1.5");
        assert_eq!(f(2.0), "2");
    }
}
