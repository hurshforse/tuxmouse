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

const GRID_X: [f64; 4] = [25.0, 33.5, 44.0, 52.5];
const GRID_W: f64 = 7.7;
const GRID_TOP: (f64, f64) = (66.0, 73.5);
const GRID_BOTTOM: (f64, f64) = (74.3, 81.0);
const GRID_BADGES: [&str; 8] = ["1", "2", "3", "4", "5", "6", "7", "8"];

/// Rectangle of side-grid key `n`.
pub fn grid_rect(n: usize) -> Shape {
    let (col, top) = grid_cell(n);
    let (y0, y1) = if top { GRID_TOP } else { GRID_BOTTOM };
    let x0 = GRID_X[col] + if top { 0.0 } else { 1.4 };
    let offset = col as f64 * 0.55;
    let (y0, y1) = (y0 + offset, y1 + offset);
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
                (23.0, 69.0),
                (24.0, 54.0),
                (27.0, 31.0),
                (30.0, 15.0),
                (32.0, 8.0),
                (34.0, 5.6),
                (39.0, 5.0),
                (50.6, 5.0),
                (50.6, 63.0),
                (45.0, 69.0),
                (43.0, 69.6),
            ]),
        ),
        hs(
            1,
            Top,
            "R",
            Shape::Poly(vec![
                (62.7, 5.5),
                (73.0, 7.0),
                (78.0, 8.3),
                (80.0, 10.0),
                (82.0, 16.0),
                (84.0, 29.0),
                (85.0, 45.0),
                (85.0, 60.0),
                (83.0, 78.0),
                (66.0, 74.0),
                (64.5, 72.0),
                (62.7, 65.0),
            ]),
        ),
        hs(2, Top, "W", Shape::Rect(53.6, 9.6, 59.7, 28.0, 3.0)),
        hs(
            3,
            Side,
            "B",
            Shape::Poly(vec![
                (40.0, 59.0),
                (44.0, 59.0),
                (45.5, 57.0),
                (56.0, 57.5),
                (60.0, 59.5),
                (56.0, 64.5),
                (54.0, 65.0),
                (41.0, 64.0),
            ]),
        ),
        hs(
            4,
            Side,
            "F",
            Shape::Poly(vec![
                (22.0, 58.5),
                (24.0, 57.0),
                (34.0, 57.0),
                (36.0, 59.0),
                (39.0, 59.0),
                (39.8, 64.0),
                (27.0, 63.5),
                (24.5, 62.0),
            ]),
        ),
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

// Paths follow the photographed silhouettes, with the side profile
// centered vertically in the same design box as the top view.
fn top_outline() -> String {
    "M 34 5.6 Q 44 3.5 63 5.5 Q 79 7 80 10 Q 85 16 87 38 C 95 40 92 52 92 60 C 102 82 94 92 82 108 C 74 128 61 135 54 135 Q 40 135 28 120 L 6 93 Q 2 89 3 80 Q 4 60 8 56 L 16 50 L 19 33 Q 20 29 24 29 L 28 12 Q 30 6 34 5.6 Z".into()
}

fn side_outline() -> String {
    "M 3 57 Q 4 51 13 46 C 24 38 41 35 54 36 C 72 36 91 52 96 69 C 101 84 87 89 62 103 Q 59 105 54 104 L 33 98 Q 29 97 28 93 L 25 80 C 22 71 3 68 3 57 Z".into()
}

// The diffuser follows the bottom lip from the thumb rest around the heel.
// Both ribbons start on the thumb side so their colour gradients agree.
fn rear_strip(view: View) -> &'static str {
    match view {
        View::Top => {
            "M 7 93 L 29 119 Q 41 133 54 133 C 62 133 74 125 81 107 L 91 94 Q 88 101 82 108 C 74 128 61 135 54 135 Q 40 135 28 120 Z"
        }
        View::Side => {
            "M 34 98 L 54 102 Q 58 103 62 101 C 84 89 95 84 96 75 C 97 85 84 91 62 103 Q 59 105 54 104 Z"
        }
    }
}

// Stylized dragon silhouette in local coordinates for both illuminated badges.
const DRAGON: &str = "M 1 8 L 5 7 L 7 5 L 10 5 L 12 2 L 12 5 L 15 1 L 14 6 L 11 9 L 12 7 L 8 8 L 7 11 L 5 9 L 3 10 Z M 6 14 Q 14 13 13 8 L 16 5 L 15 9 Q 19 7 15 1 Q 23 1 24 10 L 21 8 L 21 11 L 18 9 Q 17 14 6 14 Z";

fn decorations() -> Vec<(View, &'static str, String)> {
    use View::*;
    let mut d = vec![
        (Top,"rest","M 16 50 Q 8 83 19 90 L 28 120 L 6 93 Q 2 89 3 80 Q 4 60 8 56 Z".into()),
        (Top,"ridge","M 87 38 Q 88 67 82 108 C 94 92 102 82 92 60 C 92 52 95 40 87 38 Z".into()),
        (Top,"ridge","M 33 6 Q 26 22 22 80 L 18 89 Q 10 81 16 50 L 19 33 Q 20 29 24 29 L 28 12 Z".into()),
        (Top,"cap","M 20 32 L 24 31 L 22 43 L 18 43 Z M 18 44 L 22 45 L 21 51 L 17 50 Z M 16 53 L 20 52 L 19 57 L 15 58 Z M 15 59 L 19 58 L 18 70 L 14 68 Z M 14 70 L 18 72 L 17 77 L 13 75 Z".into()),
        (Top,"channel","M 50.6 5 L 62.7 5.5 V 65 L 50.6 63 Z".into()),
        (Top,"bezel",rounded_rect(51.7,9.0,61.6,57.5,2.0)),
        (Top,"wheel",rounded_rect(53.6,9.6,59.7,28.0,3.0)),
        (Top,"ring","M 52.9 12 V 26 M 60.4 12 V 26".into()),
        (Top,"emblem",DRAGON.into()),
        (Side,"ridge","M 3 57 C 24 52 46 50 61 52 Q 68 53 69 60 L 88 88 L 62 103 Q 59 105 54 104 L 33 98 Q 29 97 28 93 L 25 80 C 22 71 3 68 3 57 Z".into()),
        (Side,"rest","M 25 79 Q 29 84 59 85 Q 76 85 81 91 L 60 102 Q 58 103 54 102 L 33 96 Q 30 95 29 92 Z".into()),
        (Side,"seam","M 3 57 C 24 52 46 50 61 52 Q 68 53 69 60 L 88 88 M 57 51 L 59 45 Q 54 40 29 44 L 11 48".into()),
        (Side,"wheel","M 14 47 Q 19 36 31 43 Z".into()),
        (Side,"ring","M 17 43 Q 22 38 30 43 M 15 46 Q 19 42 26 44".into()),
        (Side,"cap","M 32 43 L 35 41 L 42 40 L 42 42 Z M 43 42 L 44 40 L 52 40 L 51 42 Z".into()),
        (Side,"bezel","M 21 59 Q 20 55 26 55 L 56 55.5 Q 66 56 61 62 L 58 66 L 62 68 L 64 81 Q 64 85 58 84 L 30 83 Q 26 83 25 79 Z".into()),
        (Side,"emblem",DRAGON.into()),
    ];
    // Reuse the hit paths for the molded button faces.
    for h in hotspots()
        .into_iter()
        .filter(|h| !h.detached && h.slot != 2)
    {
        d.push((
            h.view,
            if h.slot < 2 { "panel" } else { "cap" },
            h.shape.svg(),
        ));
    }
    d.push((
        Side,
        "gloss",
        "M 46 58.5 L 55 59 L 58 60 M 25 58.5 H 34".into(),
    ));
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
            let (cx, cy) = (26.0 + col as f64 * 2.4, 59.8 + row as f64 * 1.35);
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
            "rearStrip": rear_strip(v),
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
        assert_eq!(hit(View::Side, (30.0, 61.0)), Some(4));
        assert_eq!(hit(View::Side, (55.0, 61.0)), Some(3));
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
