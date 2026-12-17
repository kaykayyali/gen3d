//! Slots: named cells on a site (engine/SLOTS.md). `box.back:2,2` is row 2, column 2 of the back at level 2 (3 x 3);
//! `box.back@3:1,5` is level 3 (5 x 5); `box.back:1,1-1,3` spans those cells. Rows count from the top, seen from outside.
use shape::Site;

/// No cell is longer than this many times its width; thin faces get fewer rows or columns.
const ASPECT: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell { pub level: usize, pub from: [usize; 2], pub to: [usize; 2] }

/// Columns and rows of a site at a level: 2 x level - 1 each way, fewer on the short side so that no cell is more than
/// three times as long as it is wide.
pub fn grid(size: [f64; 2], level: usize) -> [usize; 2] {
    let n = 2 * level - 1;
    let (mut c, mut r) = (n, n);
    while r > 1 && (size[0] / c as f64) / (size[1] / r as f64) > ASPECT { r -= 2; }
    while c > 1 && (size[1] / r as f64) / (size[0] / c as f64) > ASPECT { c -= 2; }
    [c, r]
}

/// Splits `item.site:row,col` into the site key and the cell, if any.
pub fn parse(key: &str) -> Result<(String, Option<Cell>), String> {
    let Some((site, rest)) = key.split_once(':') else {
        let (s, l) = match key.split_once('@') { Some((s, l)) => (s, Some(l)), None => (key, None) };
        if l.is_some() { return Err(format!("{key}: a level needs a cell, as in {s}@3:2,2")); }
        return Ok((s.to_string(), None));
    };
    let (site, level) = match site.split_once('@') {
        Some((s, l)) => (s, l.parse::<usize>().ok().filter(|l| (1..=6).contains(l)).ok_or_else(|| format!("{key}: the level must be 1 to 6"))?),
        None => (site, 2),
    };
    let rc = |t: &str| -> Result<[usize; 2], String> {
        let (r, c) = t.split_once(',').ok_or_else(|| format!("{key}: a cell is row,col as in 2,2"))?;
        match (r.trim().parse::<usize>(), c.trim().parse::<usize>()) { (Ok(r), Ok(c)) if r > 0 && c > 0 => Ok([r, c]), _ => Err(format!("{key}: row and column count from 1")) }
    };
    let (a, b) = match rest.split_once('-') { Some((a, b)) => (rc(a)?, rc(b)?), None => { let a = rc(rest)?; (a, a) } };
    Ok((site.to_string(), Some(Cell { level, from: [a[0].min(b[0]), a[1].min(b[1])], to: [a[0].max(b[0]), a[1].max(b[1])] })))
}

/// The cell as [x0, y0, x1, y1] shares of the site from its lower left, which is what `area` and `pos` take.
pub fn area(c: &Cell, size: [f64; 2], key: &str) -> Result<[f64; 4], String> {
    let [cols, rows] = grid(size, c.level);
    if c.to[0] > rows || c.to[1] > cols {
        return Err(format!("{key}: at level {} this site is {cols} columns by {rows} rows ({:.0} x {:.0} mm); rows 1 to {rows}, columns 1 to {cols}", c.level, size[0], size[1]));
    }
    let (r0, r1) = (c.from[0] - 1, c.to[0]);
    let (c0, c1) = (c.from[1] - 1, c.to[1]);
    Ok([c0 as f64 / cols as f64, 1.0 - r1 as f64 / rows as f64, c1 as f64 / cols as f64, 1.0 - r0 as f64 / rows as f64])
}

/// One line for the model: which cells of a site are free at level 2, and who has the rest.
pub fn line(s: &Site, owners: &[([f64; 4], String)]) -> String {
    let [cols, rows] = grid(s.size, 2);
    let (cw, ch) = (s.size[0] / cols as f64, s.size[1] / rows as f64);
    let (mut free, mut taken, mut part) = (vec![], vec![], vec![]);
    for r in 1..=rows { for c in 1..=cols {
        let x0 = -s.size[0] / 2.0 + (c - 1) as f64 * cw;
        let y1 = s.size[1] / 2.0 - (r - 1) as f64 * ch;
        let cell = [x0, y1 - ch, x0 + cw, y1];
        let (mx, my) = ((cell[0] + cell[2]) / 2.0, (cell[1] + cell[3]) / 2.0);
        let over = |t: &[f64; 4]| t[2] > cell[0] + 0.01 && t[0] < cell[2] - 0.01 && t[3] > cell[1] + 0.01 && t[1] < cell[3] - 0.01;
        let who = |t: &[f64; 4]| owners.iter().find(|o| o.0 == *t).map(|o| o.1.clone()).unwrap_or_else(|| "built in".into());
        let name = format!("{r},{c}");
        match s.taken.iter().find(|t| t[0] <= mx && mx <= t[2] && t[1] <= my && my <= t[3]) {
            Some(t) => taken.push(format!("{name} {}", who(t))),
            None => if s.taken.iter().any(over) { part.push(name) } else { free.push(name) },
        }
    } }
    let mut o = format!("{} {cols}x{rows} (cells {cw:.0}x{ch:.0})", s.name);
    if taken.is_empty() && part.is_empty() { return o + ": all free"; }
    if !free.is_empty() { o += &format!(": free {}", free.join(" ")); }
    if !taken.is_empty() { o += &format!(" | taken {}", taken.join(", ")); }
    if !part.is_empty() { o += &format!(" | partly used {}", part.join(" ")); }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: [f64; 4], b: [f64; 4]) { assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12), "{a:?} {b:?}"); }
    #[test]
    fn addresses_read_from_the_top_left_and_thin_faces_lose_rows() {
        assert_eq!(grid([300.0, 300.0], 2), [3, 3]);
        assert_eq!(grid([600.0, 80.0], 2), [3, 1]);
        assert_eq!(grid([300.0, 300.0], 3), [5, 5]);
        let (s, c) = parse("hull.back:1,3").unwrap();
        assert_eq!(s, "hull.back");
        near(area(&c.unwrap(), [300.0, 300.0], "k").unwrap(), [2.0 / 3.0, 2.0 / 3.0, 1.0, 1.0]);
        let (_, c) = parse("hull.back@3:5,1").unwrap();
        near(area(&c.unwrap(), [300.0, 300.0], "k").unwrap(), [0.0, 0.0, 0.2, 0.2]);
        let (_, c) = parse("hull.back:1,1-1,3").unwrap();
        near(area(&c.unwrap(), [300.0, 300.0], "k").unwrap(), [0.0, 2.0 / 3.0, 1.0, 1.0]);
        assert_eq!(parse("hull.back").unwrap(), ("hull.back".into(), None));
        assert!(area(&parse("hull.top:2,2").unwrap().1.unwrap(), [600.0, 80.0], "hull.top:2,2").unwrap_err().contains("rows 1 to 1"));
        assert!(parse("hull.back:0,1").is_err());
    }
    #[test]
    fn the_line_names_who_has_a_cell() {
        let mut s = Site::new("hull.back", [0.0, 1.0, 0.0], [0.0; 3], [300.0, 300.0]);
        s.taken.push([-40.0, -40.0, 40.0, 40.0]);
        s.taken.push([100.0, 100.0, 150.0, 150.0]);
        let l = line(&s, &[([-40.0, -40.0, 40.0, 40.0], "hatch".into())]);
        assert!(l.contains("taken 1,3 built in, 2,2 hatch"), "{l}");
        assert!(l.contains("free 1,1 1,2 2,1"), "{l}");
    }
}
