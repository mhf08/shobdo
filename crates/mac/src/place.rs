//! Where the list goes. As on a Mac: points, counted from the bottom left.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

const GAP: f64 = 4.0;

/// Just below the word, or above it when there is no room. Always inside the screen.
pub fn beside(word: Area, width: f64, height: f64, screen: Area) -> Area {
    let x = word.x.min(screen.x + screen.width - width).max(screen.x);
    let below = word.y - GAP - height;
    let y = if below < screen.y { word.y + word.height + GAP } else { below };
    Area { x, y: y.min(screen.y + screen.height - height).max(screen.y), width, height }
}

/// Some apps do not know where the word is. They say "nowhere" or a place on no screen.
pub fn screen_of(word: Area, screens: &[Area]) -> Option<Area> {
    let sound = [word.x, word.y, word.width, word.height].iter().all(|n| n.is_finite()) && word.height > 0.0;
    let holds = |s: &&Area| word.x >= s.x - 1.0 && word.x <= s.x + s.width + 1.0 && word.y >= s.y - word.height && word.y <= s.y + s.height;
    screens.iter().find(holds).copied().filter(|_| sound)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: Area = Area { x: 0.0, y: 0.0, width: 1000.0, height: 800.0 };
    const LEFT: Area = Area { x: -1000.0, ..SCREEN };

    fn word(x: f64, y: f64) -> Area {
        Area { x, y, width: 0.0, height: 20.0 }
    }

    #[test]
    fn below_the_word_or_above() {
        assert_eq!(beside(word(100.0, 500.0), 150.0, 160.0, SCREEN), Area { x: 100.0, y: 336.0, width: 150.0, height: 160.0 });
        assert_eq!(beside(word(100.0, 100.0), 150.0, 160.0, SCREEN).y, 124.0);
        assert_eq!(beside(word(980.0, 500.0), 150.0, 160.0, SCREEN).x, 850.0);
        assert_eq!(beside(word(-500.0, 500.0), 150.0, 160.0, LEFT).x, -500.0);
    }

    #[test]
    fn the_right_screen() {
        assert_eq!(screen_of(word(-5.0, 100.0), &[SCREEN, LEFT]), Some(LEFT));
        assert_eq!(screen_of(word(5.0, 100.0), &[SCREEN, LEFT]), Some(SCREEN));
        for lost in [word(5000.0, 0.0), word(f64::NAN, 0.0), Area::default()] {
            assert_eq!(screen_of(lost, &[SCREEN, LEFT]), None);
        }
    }
}
