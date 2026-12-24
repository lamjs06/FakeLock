//! Where the cards of the lock screen stand: laid out above each other, folded into a stack, or tucked away. As in the old app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place { /// top edge, size, how visible
    pub y: f32, pub s: f32, pub a: f32, /// only this much of its lower end shows; behind the front card
    pub strip: Option<f32>, /// it can be clicked
    pub free: bool }
/// `cards`: height and presence (0 to 1), top one first. `fold`: how many cards are still in the stack behind its front card;
/// one more than that tucks the whole stack away, below 0 the list is pulled down. `u` = a 360th of the card width.
pub fn places(cards: &[(f32, f32)], fold: f32, gap: f32, bottom: f32, u: f32) -> Vec<Place> {
    let n: f32 = cards.iter().map(|c| c.1).sum(); let behind = (n - 1.0).max(0.0); let hid = (fold - behind).clamp(0.0, 1.0); let over = (-fold).max(0.0) * 140.0 * u; let f = fold.clamp(0.0, behind);
    let peek = 10.0 * u; let front = bottom - peek * f.min(2.0); let (mut edge, mut below) = (bottom, 0.0); let mut out = vec![Place { y: bottom, s: 1.0, a: 0.0, strip: None, free: false }; cards.len()];
    for (i, &(h, k)) in cards.iter().enumerate().rev() {
        if k <= 0.01 { continue; } let d = f - below; below += k; let p = &mut out[i];
        if d > 0.001 {
            let c = d.min(2.0); p.s = 1.0 - 0.06 * c; p.y = front + peek * c - h * p.s; p.a = (3.0 - d).clamp(0.0, 1.0); p.free = d < 0.1; let v = ((peek * c + 24.0 * u) / p.s).min(h); p.strip = Some(v + (h - v) * (1.0 - d).max(0.0)); edge += (p.y - gap - edge) * k;
        } else { let b = front + (edge - front) * (-d / (below - k).clamp(0.001, 1.0)).min(1.0); p.y = b - h; p.a = 1.0; p.free = true; edge = b - (h + gap) * k; }
        p.a *= (k * 3.0).min(1.0) * (1.0 - hid); p.y += over + 70.0 * u * hid; p.free &= hid < 0.5;
    }
    out
}
/// past an end the wheel only stretches: at most `size`
pub fn stretch(x: f64, hi: f64, size: f64) -> f64 { let rub = |d: f64| size * (1.0 - 1.0 / (d * 0.55 / size + 1.0)); if x > hi { hi + rub(x - hi) } else if x < 0.0 { -rub(-x) } else { x } }
#[cfg(test)]
mod tests {
    use super::*;
    const C: [(f32, f32); 4] = [(160.0, 1.0), (60.0, 1.0), (60.0, 1.0), (60.0, 1.0)];
    #[test] fn laid_out_has_equal_gaps() { let p = places(&C, 0.0, 10.0, 800.0, 1.0); assert_eq!(p.iter().map(|p| p.y).collect::<Vec<_>>(), [430.0, 600.0, 670.0, 740.0]); assert!(p.iter().all(|p| p.free && p.a == 1.0 && p.strip.is_none())); }
    #[test] fn folded_shows_the_front_and_two_edges() { let p = places(&C, 3.0, 10.0, 800.0, 1.0); assert_eq!(p[0].y + 160.0, 780.0); assert!(p[0].free && !p[1].free && p[1].a == 1.0 && p[2].a == 1.0 && p[3].a == 0.0); assert!((p[1].y + 60.0 * p[1].s - 790.0).abs() < 0.01 && (p[2].y + 60.0 * p[2].s - 800.0).abs() < 0.01); }
    #[test] fn one_step_brings_up_one_card() { let p = places(&C, 2.0, 10.0, 800.0, 1.0); assert_eq!((p[1].y + 60.0, p[0].y + 160.0), (780.0, 710.0)); assert!(p[1].free && !p[2].free); let h = places(&C, 2.5, 10.0, 800.0, 1.0); assert!(h[0].y > p[0].y && h[0].y < 620.0); }
    #[test] fn tucked_away_cannot_be_clicked() { assert!(places(&C, 4.0, 10.0, 800.0, 1.0).iter().all(|p| p.a == 0.0 && !p.free)); assert!(places(&[], 0.0, 10.0, 800.0, 1.0).is_empty()); }
    #[test] fn a_card_that_appears_pushes_the_ones_above() { let mut c = C; c[3].1 = 0.5; let p = places(&c, 0.0, 10.0, 800.0, 1.0); assert_eq!((p[3].y, p[2].y), (740.0, 705.0)); }
    #[test] fn the_wheel_stretches_past_the_ends() { assert_eq!(stretch(2.0, 4.0, 0.6), 2.0); assert!(stretch(9.0, 4.0, 0.6) < 4.6 && stretch(-9.0, 4.0, 0.6) > -0.6); }
}
