//! K9: Extruded 3D geometric sans-serif signage lettering (`text_mesh`).
//! Produces closed manifold `Part`s on a normalized `[0..1]` cap-height grid scaled to `height_mm`
//! and extruded `+Z` by `depth_mm`, centered horizontally and vertically around the XY origin.
use crate::{poly::extrude_poly, Material, Part};

type P2 = [f64; 2];
type Contour = (Vec<P2>, Vec<Vec<P2>>);

/// Signed shoelace area (positive = CCW, negative = CW).
fn signed_area(pts: &[P2]) -> f64 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..n {
        let p = pts[i];
        let q = pts[(i + 1) % n];
        a += p[0] * q[1] - q[0] * p[1];
    }
    0.5 * a
}

fn ensure_ccw(mut pts: Vec<P2>) -> Vec<P2> {
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    pts
}

fn ensure_cw(mut pts: Vec<P2>) -> Vec<P2> {
    if signed_area(&pts) > 0.0 {
        pts.reverse();
    }
    pts
}

fn rect_ccw(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P2> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

fn rect_cw(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P2> {
    vec![[x0, y0], [x0, y1], [x1, y1], [x1, y0]]
}

fn chamfer_rect_ccw(x0: f64, y0: f64, x1: f64, y1: f64, c: f64) -> Vec<P2> {
    vec![
        [x0 + c, y0],
        [x1 - c, y0],
        [x1, y0 + c],
        [x1, y1 - c],
        [x1 - c, y1],
        [x0 + c, y1],
        [x0, y1 - c],
        [x0, y0 + c],
    ]
}

fn chamfer_rect_cw(x0: f64, y0: f64, x1: f64, y1: f64, c: f64) -> Vec<P2> {
    ensure_cw(chamfer_rect_ccw(x0, y0, x1, y1, c))
}

fn single(outer: Vec<P2>, holes: Vec<Vec<P2>>) -> Vec<Contour> {
    vec![(ensure_ccw(outer), holes.into_iter().map(ensure_cw).collect())]
}

/// Supported glyph list for error messages.
pub const SUPPORTED_CHARS: &str = "A-Z (a-z uppercased), 0-9, space, newline, - / . : ! + & # _";

/// Return `(advance_width, contours)` in normalized height-1.0 glyph units.
fn glyph_def(ch: char) -> Result<(f64, Vec<Contour>), String> {
    let t = 0.16;
    match ch {
        'A' => Ok((
            0.68,
            single(
                vec![
                    [0.0, 0.0], [0.16, 0.0], [0.22, 0.26], [0.46, 0.26],
                    [0.52, 0.0], [0.68, 0.0], [0.42, 1.0], [0.26, 1.0],
                ],
                vec![vec![[0.255, 0.42], [0.34, 0.78], [0.425, 0.42]]],
            ),
        )),
        'B' => Ok((
            0.62,
            single(
                vec![
                    [0.0, 0.0], [0.54, 0.0], [0.62, 0.10], [0.62, 0.42],
                    [0.54, 0.50], [0.60, 0.58], [0.60, 0.90], [0.52, 1.0], [0.0, 1.0],
                ],
                vec![
                    rect_cw(t, 0.14, 0.46, 0.42),
                    rect_cw(t, 0.58, 0.44, 0.86),
                ],
            ),
        )),
        'C' => Ok((
            0.62,
            single(
                vec![
                    [0.10, 0.0], [0.54, 0.0], [0.62, 0.10], [0.62, 0.26],
                    [0.46, 0.26], [0.46, 0.16], [0.16, 0.16], [0.16, 0.84],
                    [0.46, 0.84], [0.46, 0.74], [0.62, 0.74], [0.62, 0.90],
                    [0.54, 1.0], [0.10, 1.0], [0.0, 0.90], [0.0, 0.10],
                ],
                vec![],
            ),
        )),
        'D' => Ok((
            0.62,
            single(
                vec![
                    [0.0, 0.0], [0.48, 0.0], [0.62, 0.16], [0.62, 0.84],
                    [0.48, 1.0], [0.0, 1.0],
                ],
                vec![vec![[t, t], [t, 1.0 - t], [0.40, 1.0 - t], [0.46, 0.76], [0.46, 0.24], [0.40, t]]],
            ),
        )),
        'E' => Ok((
            0.56,
            single(
                vec![
                    [0.0, 0.0], [0.56, 0.0], [0.56, 0.16], [0.16, 0.16],
                    [0.16, 0.42], [0.48, 0.42], [0.48, 0.58], [0.16, 0.58],
                    [0.16, 0.84], [0.56, 0.84], [0.56, 1.0], [0.0, 1.0],
                ],
                vec![],
            ),
        )),
        'F' => Ok((
            0.54,
            single(
                vec![
                    [0.0, 0.0], [0.16, 0.0], [0.16, 0.42], [0.48, 0.42],
                    [0.48, 0.58], [0.16, 0.58], [0.16, 0.84], [0.54, 0.84],
                    [0.54, 1.0], [0.0, 1.0],
                ],
                vec![],
            ),
        )),
        'G' => Ok((
            0.64,
            single(
                vec![
                    [0.10, 0.0], [0.54, 0.0], [0.64, 0.10], [0.64, 0.54],
                    [0.34, 0.54], [0.34, 0.38], [0.48, 0.38], [0.48, 0.16],
                    [0.16, 0.16], [0.16, 0.84], [0.48, 0.84], [0.48, 0.74],
                    [0.64, 0.74], [0.64, 0.90], [0.54, 1.0], [0.10, 1.0],
                    [0.0, 0.90], [0.0, 0.10],
                ],
                vec![],
            ),
        )),
        'H' => Ok((
            0.62,
            single(
                vec![
                    [0.0, 0.0], [0.16, 0.0], [0.16, 0.42], [0.46, 0.42],
                    [0.46, 0.0], [0.62, 0.0], [0.62, 1.0], [0.46, 1.0],
                    [0.46, 0.58], [0.16, 0.58], [0.16, 1.0], [0.0, 1.0],
                ],
                vec![],
            ),
        )),
        'I' => Ok((0.24, single(rect_ccw(0.04, 0.0, 0.20, 1.0), vec![]))),
        'J' => Ok((
            0.54,
            single(
                vec![
                    [0.10, 0.0], [0.44, 0.0], [0.54, 0.10], [0.54, 1.0],
                    [0.38, 1.0], [0.38, 0.16], [0.16, 0.16], [0.16, 0.30],
                    [0.0, 0.30], [0.0, 0.10],
                ],
                vec![],
            ),
        )),
        'K' => Ok((
            0.62,
            single(
                vec![
                    [0.0, 0.0], [0.16, 0.0], [0.16, 0.40], [0.42, 0.0],
                    [0.62, 0.0], [0.30, 0.50], [0.62, 1.0], [0.42, 1.0],
                    [0.16, 0.60], [0.16, 1.0], [0.0, 1.0],
                ],
                vec![],
            ),
        )),
        'L' => Ok((
            0.54,
            single(
                vec![
                    [0.0, 0.0], [0.54, 0.0], [0.54, 0.16], [0.16, 0.16],
                    [0.16, 1.0], [0.0, 1.0],
                ],
                vec![],
            ),
        )),
        'M' => Ok((
            0.76,
            single(
                vec![
                    [0.0, 0.0], [0.15, 0.0], [0.15, 0.62], [0.31, 0.22],
                    [0.45, 0.22], [0.61, 0.62], [0.61, 0.0], [0.76, 0.0],
                    [0.76, 1.0], [0.58, 1.0], [0.38, 0.46], [0.18, 1.0], [0.0, 1.0],
                ],
                vec![],
            ),
        )),
        'N' => Ok((
            0.64,
            single(
                vec![
                    [0.0, 0.0], [0.16, 0.0], [0.16, 0.68], [0.48, 0.0],
                    [0.64, 0.0], [0.64, 1.0], [0.48, 1.0], [0.48, 0.32],
                    [0.16, 1.0], [0.0, 1.0],
                ],
                vec![],
            ),
        )),
        'O' => Ok((
            0.64,
            single(
                chamfer_rect_ccw(0.0, 0.0, 0.64, 1.0, 0.12),
                vec![chamfer_rect_cw(t, t, 0.64 - t, 1.0 - t, 0.06)],
            ),
        )),
        'P' => Ok((
            0.60,
            single(
                vec![
                    [0.0, 0.0], [0.16, 0.0], [0.16, 0.42], [0.50, 0.42],
                    [0.60, 0.52], [0.60, 0.90], [0.50, 1.0], [0.0, 1.0],
                ],
                vec![rect_cw(t, 0.58, 0.44, 0.84)],
            ),
        )),
        'Q' => Ok((
            0.66,
            single(
                vec![
                    [0.12, 0.0], [0.46, 0.0], [0.56, -0.10], [0.66, 0.0],
                    [0.57, 0.10], [0.64, 0.16], [0.64, 0.88], [0.52, 1.0],
                    [0.12, 1.0], [0.0, 0.88], [0.0, 0.12],
                ],
                vec![chamfer_rect_cw(t, t, 0.64 - t, 1.0 - t, 0.06)],
            ),
        )),
        'R' => Ok((
            0.62,
            single(
                vec![
                    [0.0, 0.0], [0.16, 0.0], [0.16, 0.42], [0.30, 0.42],
                    [0.45, 0.0], [0.62, 0.0], [0.45, 0.45], [0.52, 0.45],
                    [0.60, 0.54], [0.60, 0.90], [0.50, 1.0], [0.0, 1.0],
                ],
                vec![rect_cw(t, 0.58, 0.44, 0.84)],
            ),
        )),
        'S' => Ok((
            0.62,
            single(
                vec![
                    [0.0, 0.10], [0.10, 0.0], [0.52, 0.0], [0.62, 0.10],
                    [0.62, 0.46], [0.52, 0.56], [0.16, 0.56], [0.16, 0.84],
                    [0.46, 0.84], [0.46, 0.72], [0.62, 0.72], [0.62, 0.90],
                    [0.52, 1.0], [0.10, 1.0], [0.0, 0.90], [0.0, 0.52],
                    [0.10, 0.42], [0.46, 0.42], [0.46, 0.16], [0.16, 0.16],
                    [0.16, 0.28], [0.0, 0.28],
                ],
                vec![],
            ),
        )),
        'T' => Ok((
            0.60,
            single(
                vec![
                    [0.22, 0.0], [0.38, 0.0], [0.38, 0.84], [0.60, 0.84],
                    [0.60, 1.0], [0.0, 1.0], [0.0, 0.84], [0.22, 0.84],
                ],
                vec![],
            ),
        )),
        'U' => Ok((
            0.62,
            single(
                vec![
                    [0.10, 0.0], [0.52, 0.0], [0.62, 0.10], [0.62, 1.0],
                    [0.46, 1.0], [0.46, 0.16], [0.16, 0.16], [0.16, 1.0],
                    [0.0, 1.0], [0.0, 0.10],
                ],
                vec![],
            ),
        )),
        'V' => Ok((
            0.66,
            single(
                vec![
                    [0.25, 0.0], [0.41, 0.0], [0.66, 1.0], [0.50, 1.0],
                    [0.33, 0.24], [0.16, 1.0], [0.0, 1.0],
                ],
                vec![],
            ),
        )),
        'W' => Ok((
            0.80,
            single(
                vec![
                    [0.12, 0.0], [0.28, 0.0], [0.40, 0.44], [0.52, 0.0],
                    [0.68, 0.0], [0.80, 1.0], [0.64, 1.0], [0.57, 0.30],
                    [0.47, 0.72], [0.33, 0.72], [0.23, 0.30], [0.16, 1.0],
                    [0.0, 1.0],
                ],
                vec![],
            ),
        )),
        'X' => Ok((
            0.64,
            single(
                vec![
                    [0.0, 0.0], [0.18, 0.0], [0.32, 0.34], [0.46, 0.0],
                    [0.64, 0.0], [0.42, 0.50], [0.64, 1.0], [0.46, 1.0],
                    [0.32, 0.66], [0.18, 1.0], [0.0, 1.0], [0.22, 0.50],
                ],
                vec![],
            ),
        )),
        'Y' => Ok((
            0.64,
            single(
                vec![
                    [0.24, 0.0], [0.40, 0.0], [0.40, 0.42], [0.64, 1.0],
                    [0.46, 1.0], [0.32, 0.62], [0.18, 1.0], [0.0, 1.0],
                    [0.24, 0.42],
                ],
                vec![],
            ),
        )),
        'Z' => Ok((
            0.60,
            single(
                vec![
                    [0.0, 0.0], [0.60, 0.0], [0.60, 0.16], [0.22, 0.16],
                    [0.60, 0.84], [0.60, 1.0], [0.0, 1.0], [0.0, 0.84],
                    [0.38, 0.84], [0.0, 0.16],
                ],
                vec![],
            ),
        )),
        '0' => Ok((
            0.58,
            single(
                chamfer_rect_ccw(0.0, 0.0, 0.58, 1.0, 0.12),
                vec![chamfer_rect_cw(0.15, 0.15, 0.43, 0.85, 0.06)],
            ),
        )),
        '1' => Ok((
            0.38,
            single(
                vec![
                    [0.0, 0.0], [0.38, 0.0], [0.38, 0.15], [0.27, 0.15],
                    [0.27, 1.0], [0.12, 1.0], [0.0, 0.82], [0.0, 0.68],
                    [0.11, 0.78], [0.11, 0.15], [0.0, 0.15],
                ],
                vec![],
            ),
        )),
        '2' => Ok((
            0.58,
            single(
                vec![
                    [0.0, 0.0], [0.58, 0.0], [0.58, 0.16], [0.19, 0.16],
                    [0.58, 0.58], [0.58, 0.90], [0.48, 1.0], [0.10, 1.0],
                    [0.0, 0.90], [0.0, 0.72], [0.16, 0.72], [0.16, 0.84],
                    [0.42, 0.84], [0.42, 0.63], [0.0, 0.16],
                ],
                vec![],
            ),
        )),
        '3' => Ok((
            0.58,
            single(
                vec![
                    [0.10, 0.0], [0.48, 0.0], [0.58, 0.10], [0.58, 0.44],
                    [0.50, 0.50], [0.58, 0.56], [0.58, 0.90], [0.48, 1.0],
                    [0.10, 1.0], [0.0, 0.90], [0.0, 0.74], [0.16, 0.74],
                    [0.16, 0.84], [0.42, 0.84], [0.42, 0.58], [0.22, 0.58],
                    [0.22, 0.42], [0.42, 0.42], [0.42, 0.16], [0.16, 0.16],
                    [0.16, 0.26], [0.0, 0.26], [0.0, 0.10],
                ],
                vec![],
            ),
        )),
        '4' => Ok((
            0.62,
            single(
                vec![
                    [0.36, 0.0], [0.52, 0.0], [0.52, 0.26], [0.62, 0.26],
                    [0.62, 0.42], [0.52, 0.42], [0.52, 1.0], [0.34, 1.0],
                    [0.0, 0.42], [0.0, 0.26], [0.36, 0.26],
                ],
                vec![vec![[0.17, 0.42], [0.36, 0.74], [0.36, 0.42]]],
            ),
        )),
        '5' => Ok((
            0.58,
            single(
                vec![
                    [0.10, 0.0], [0.48, 0.0], [0.58, 0.10], [0.58, 0.48],
                    [0.48, 0.58], [0.16, 0.58], [0.16, 0.84], [0.56, 0.84],
                    [0.56, 1.0], [0.0, 1.0], [0.0, 0.42], [0.42, 0.42],
                    [0.42, 0.16], [0.16, 0.16], [0.16, 0.28], [0.0, 0.28],
                    [0.0, 0.10],
                ],
                vec![],
            ),
        )),
        '6' => Ok((
            0.58,
            single(
                vec![
                    [0.10, 0.0], [0.48, 0.0], [0.58, 0.10], [0.58, 0.48],
                    [0.48, 0.58], [0.16, 0.58], [0.16, 0.84], [0.44, 0.84],
                    [0.44, 0.74], [0.58, 0.74], [0.58, 0.90], [0.48, 1.0],
                    [0.10, 1.0], [0.0, 0.90], [0.0, 0.10],
                ],
                vec![rect_cw(0.16, 0.15, 0.42, 0.43)],
            ),
        )),
        '7' => Ok((
            0.58,
            single(
                vec![
                    [0.16, 0.0], [0.34, 0.0], [0.58, 0.84], [0.58, 1.0],
                    [0.0, 1.0], [0.0, 0.84], [0.41, 0.84],
                ],
                vec![],
            ),
        )),
        '8' => Ok((
            0.58,
            single(
                vec![
                    [0.10, 0.0], [0.48, 0.0], [0.58, 0.10], [0.58, 0.42],
                    [0.50, 0.50], [0.58, 0.58], [0.58, 0.90], [0.48, 1.0],
                    [0.10, 1.0], [0.0, 0.90], [0.0, 0.58], [0.08, 0.50],
                    [0.0, 0.42], [0.0, 0.10],
                ],
                vec![
                    rect_cw(0.16, 0.14, 0.42, 0.42),
                    rect_cw(0.16, 0.58, 0.42, 0.86),
                ],
            ),
        )),
        '9' => Ok((
            0.58,
            single(
                vec![
                    [0.10, 0.0], [0.48, 0.0], [0.58, 0.10], [0.58, 0.90],
                    [0.48, 1.0], [0.10, 1.0], [0.0, 0.90], [0.0, 0.52],
                    [0.10, 0.42], [0.42, 0.42], [0.42, 0.16], [0.14, 0.16],
                    [0.14, 0.26], [0.0, 0.26], [0.0, 0.10],
                ],
                vec![rect_cw(0.16, 0.57, 0.42, 0.85)],
            ),
        )),
        '-' => Ok((0.36, single(rect_ccw(0.02, 0.42, 0.34, 0.58), vec![]))),
        '_' => Ok((0.56, single(rect_ccw(0.0, 0.0, 0.56, 0.14), vec![]))),
        '.' => Ok((0.24, single(rect_ccw(0.04, 0.0, 0.20, 0.16), vec![]))),
        ':' => Ok((
            0.24,
            vec![
                (rect_ccw(0.04, 0.12, 0.20, 0.28), vec![]),
                (rect_ccw(0.04, 0.62, 0.20, 0.78), vec![]),
            ],
        )),
        '!' => Ok((
            0.24,
            vec![
                (rect_ccw(0.04, 0.0, 0.20, 0.16), vec![]),
                (rect_ccw(0.04, 0.28, 0.20, 1.0), vec![]),
            ],
        )),
        '/' => Ok((
            0.46,
            single(vec![[0.0, 0.0], [0.16, 0.0], [0.46, 1.0], [0.30, 1.0]], vec![]),
        )),
        '+' => Ok((
            0.56,
            single(
                vec![
                    [0.20, 0.20], [0.36, 0.20], [0.36, 0.42], [0.56, 0.42],
                    [0.56, 0.58], [0.36, 0.58], [0.36, 0.80], [0.20, 0.80],
                    [0.20, 0.58], [0.0, 0.58], [0.0, 0.42], [0.20, 0.42],
                ],
                vec![],
            ),
        )),
        '&' => Ok((
            0.66,
            single(
                vec![
                    [0.10, 0.0], [0.42, 0.0], [0.50, 0.10], [0.66, 0.0],
                    [0.66, 0.14], [0.54, 0.24], [0.62, 0.44], [0.48, 0.44],
                    [0.44, 0.34], [0.42, 0.46], [0.52, 0.56], [0.52, 0.90],
                    [0.42, 1.0], [0.12, 1.0], [0.02, 0.90], [0.02, 0.58],
                    [0.10, 0.50], [0.0, 0.42], [0.0, 0.10],
                ],
                vec![
                    rect_cw(0.14, 0.14, 0.34, 0.42),
                    rect_cw(0.16, 0.58, 0.38, 0.86),
                ],
            ),
        )),
        '#' => Ok((
            0.68,
            single(
                vec![
                    [0.14, 0.0], [0.28, 0.0], [0.28, 0.24], [0.40, 0.24],
                    [0.40, 0.0], [0.54, 0.0], [0.54, 0.24], [0.68, 0.24],
                    [0.68, 0.38], [0.54, 0.38], [0.54, 0.62], [0.68, 0.62],
                    [0.68, 0.76], [0.54, 0.76], [0.54, 1.0], [0.40, 1.0],
                    [0.40, 0.76], [0.28, 0.76], [0.28, 1.0], [0.14, 1.0],
                    [0.14, 0.76], [0.0, 0.76], [0.0, 0.62], [0.14, 0.62],
                    [0.14, 0.38], [0.0, 0.38], [0.0, 0.24], [0.14, 0.24],
                ],
                vec![rect_cw(0.28, 0.38, 0.40, 0.62)],
            ),
        )),
        ' ' => Ok((0.36, vec![])),
        _ => Err(format!("text_mesh: unsupported character '{ch}' (supported: {SUPPORTED_CHARS})")),
    }
}

/// Measure horizontal advance width of a single line in cap-height=1.0 units.
pub fn measure_line_units(line: &str, tracking: f64) -> Result<f64, String> {
    let mut w = 0.0;
    let mut count = 0usize;
    for raw in line.chars() {
        let ch = raw.to_ascii_uppercase();
        let (gw, _) = glyph_def(ch)?;
        if count > 0 {
            w += tracking;
        }
        w += gw;
        count += 1;
    }
    Ok(w)
}

/// Extrude ASCII signage lettering into closed manifold `Part`s centered around XY=(0, 0),
/// standing from `z = 0` to `z = depth_mm`.
pub fn text_mesh(
    name: &str,
    mat: Material,
    text: &str,
    height_mm: f64,
    depth_mm: f64,
    tracking: f64,
) -> Result<Vec<Part>, String> {
    if text.trim().is_empty() {
        return Err(format!("text_mesh {name}: text must not be empty"));
    }
    if !(height_mm > 1.0 && height_mm.is_finite()) {
        return Err(format!("text_mesh {name}: height_mm must be > 1.0, got {height_mm}"));
    }
    if !(depth_mm > 0.2 && depth_mm.is_finite()) {
        return Err(format!("text_mesh {name}: depth_mm must be > 0.2, got {depth_mm}"));
    }
    if !(tracking >= 0.0 && tracking.is_finite()) {
        return Err(format!("text_mesh {name}: tracking must be >= 0.0, got {tracking}"));
    }

    let lines: Vec<&str> = text.split('\n').collect();
    let line_pitch = 1.35;
    let total_h = (lines.len() as f64 - 1.0) * line_pitch + 1.0;
    let mut parts = Vec::new();
    let mut idx = 0usize;

    for (li, line) in lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        let lw = measure_line_units(line, tracking)?;
        let mut cursor_x = -0.5 * lw;
        let baseline_y = 0.5 * total_h - 1.0 - (li as f64) * line_pitch;

        for (ci, raw) in line.chars().enumerate() {
            let ch = raw.to_ascii_uppercase();
            let (gw, contours) = glyph_def(ch)?;
            for (ki, (outer, holes)) in contours.into_iter().enumerate() {
                let sc = |p: P2| -> P2 { [(p[0] + cursor_x) * height_mm, (p[1] + baseline_y) * height_mm] };
                let o_mm: Vec<P2> = outer.into_iter().map(sc).collect();
                let h_mm: Vec<Vec<P2>> = holes.into_iter().map(|h| h.into_iter().map(sc).collect()).collect();
                let pname = if ki == 0 {
                    format!("{name}_{idx}")
                } else {
                    format!("{name}_{idx}_{ki}")
                };
                let p = extrude_poly(&pname, mat, &o_mm, &h_mm, depth_mm)
                    .map_err(|e| format!("text_mesh {name} line {li} char '{ch}': {e}"))?;
                parts.push(p);
                idx += 1;
            }
            if ci + 1 < line.len() {
                cursor_x += gw + tracking;
            } else {
                cursor_x += gw;
            }
        }
    }

    if parts.is_empty() {
        return Err(format!("text_mesh {name}: text produced no geometry"));
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_supported_glyphs_are_watertight_manifold() {
        let m = Material::new("M_Test_Glyph", [0.9, 0.9, 0.9], 0.0, 0.4);
        let chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-/.:!+&#_";
        for ch in chars.chars() {
            let s = ch.to_string();
            let parts = text_mesh("g", m, &s, 100.0, 10.0, 0.16)
                .unwrap_or_else(|e| panic!("glyph '{ch}' failed: {e}"));
            assert!(!parts.is_empty(), "glyph '{ch}' emitted no parts");
            for p in &parts {
                let faults = p.faults();
                assert!(faults.is_empty(), "glyph '{ch}' part {} faults: {faults:?}", p.name);
                assert!(p.volume() > 10.0, "glyph '{ch}' part {} volume too small: {}", p.name, p.volume());
                let (lo, hi) = p.bounds();
                assert!((hi[2] - lo[2] - 10.0).abs() < 1e-4, "glyph '{ch}' bad depth: {}", hi[2] - lo[2]);
                assert!(lo[1] >= -65.0 && hi[1] <= 55.0, "glyph '{ch}' out of Y range: [{}, {}]", lo[1], hi[1]);
            }
        }
    }

    #[test]
    fn multiline_text_centers_and_rejects_bad_inputs() {
        let m = Material::new("M_Test_Sign", [0.9, 0.9, 0.9], 0.0, 0.4);
        let parts = text_mesh("sign", m, "STOP\nHERE", 100.0, 8.0, 0.16).unwrap();
        let (lo, hi) = crate::bounds(&parts);
        let cx = 0.5 * (lo[0] + hi[0]);
        let cy = 0.5 * (lo[1] + hi[1]);
        assert!(cx.abs() < 1e-3, "expected centered X, got {cx}");
        assert!(cy.abs() < 1e-3, "expected centered Y, got {cy}");
        assert!((hi[1] - lo[1] - 235.0).abs() < 1e-3, "expected 2-line height 235 mm, got {}", hi[1] - lo[1]);
        assert!((hi[2] - lo[2] - 8.0).abs() < 1e-4, "expected depth 8 mm, got {}", hi[2] - lo[2]);

        assert!(text_mesh("bad", m, "   ", 100.0, 8.0, 0.16).is_err());
        assert!(text_mesh("bad", m, "OK", 0.5, 8.0, 0.16).is_err());
        assert!(text_mesh("bad", m, "OK", 100.0, 0.1, 0.16).is_err());
        assert!(text_mesh("bad", m, "A@B", 100.0, 8.0, 0.16).is_err());
    }
}
