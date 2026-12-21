// Where the island goes while it is dragged: it follows the pointer, except near its home spot
// (top center), which pulls it in like a magnet and holds it once it is close.

/// How far from home, in logical pixels, the pull starts, and where it takes hold.
pub const PULL: f32 = 90.0;
pub const HOLD: f32 = 26.0;

/// `raw`: where the pointer would put the island; `home`: its home spot; `scale`: device pixels per logical pixel.
/// Returns the place to show it, and whether it is held at home.
pub fn place(raw: (f32, f32), home: (f32, f32), scale: f32) -> ((f32, f32), bool) {
    let (dx, dy) = (home.0 - raw.0, home.1 - raw.1);
    let d = (dx * dx + dy * dy).sqrt() / scale;
    if d <= HOLD {
        return (home, true);
    }
    if d >= PULL {
        return (raw, false);
    }
    // 0 at the edge of the pull, 1 where it takes hold; the pull grows faster as it gets close
    let f = 1.0 - (d - HOLD) / (PULL - HOLD);
    let k = 0.55 * f * f;
    ((raw.0 + dx * k, raw.1 + dy * k), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_away_follows_the_pointer() {
        assert_eq!(place((500.0, 400.0), (0.0, 0.0), 1.0), ((500.0, 400.0), false));
    }

    #[test]
    fn close_snaps_home() {
        assert_eq!(place((10.0, 12.0), (0.0, 0.0), 1.0), ((0.0, 0.0), true));
        // the same distance in device pixels is less at 200 %
        assert_eq!(place((40.0, 0.0), (0.0, 0.0), 2.0), ((0.0, 0.0), true));
    }

    #[test]
    fn in_between_is_pulled_part_way() {
        let ((x, _), held) = place((60.0, 0.0), (0.0, 0.0), 1.0);
        assert!(!held && x < 60.0 && x > 30.0, "{x}");
        // and the pull never jumps backwards as the pointer comes closer
        let mut last = f32::MAX;
        for r in (27..90).rev() {
            let ((x, _), _) = place((r as f32, 0.0), (0.0, 0.0), 1.0);
            assert!(x <= last + 0.001);
            last = x;
        }
    }
}
