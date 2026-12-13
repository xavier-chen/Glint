use crate::i18n::tr;
use crate::Swatch;

// Keep indices stable: settings from previous releases store the selected index.
// Values are text, surface, outline, accent, accent background and both preview stops.
#[rustfmt::skip]
const THEMES: [(&str, [u32; 7]); 9] = [
    ("Moon", [0x292742, 0xffffff, 0xe1e0ee, 0x6350dc, 0xefeaff, 0xddd9ff, 0xc5e2ff]),
    ("Dusk", [0xf0effa, 0x242537, 0x474961, 0xc3afff, 0x43395e, 0x7973ac, 0xb5bff6]),
    ("Teal", [0xdffbf4, 0x103935, 0x335956, 0x77f3cd, 0x19564e, 0x8dd9cd, 0xccf1e2]),
    ("Almond", [0x44332a, 0xfffaf1, 0xead6bc, 0xae4916, 0xffe5c9, 0xffd1ac, 0xffedc7]),
    ("Sky", [0x1b3858, 0xf2f9ff, 0xbad7f5, 0x1156b2, 0xd7eaff, 0xa1ceff, 0xd0f4fc]),
    ("Blush", [0x51263e, 0xfff5f8, 0xf1c7d7, 0xa62057, 0xffdcea, 0xffbdd3, 0xffeadc]),
    ("Jade", [0x203f36, 0xf1fbf3, 0xb9ddc8, 0x146544, 0xd1f0db, 0x99debc, 0xeaf2c4]),
    ("Orbit", [0xe2f3ff, 0x11243e, 0x335679, 0x80d9ff, 0x1c4668, 0x5c8dce, 0x9ccfe6]),
    ("Amber", [0xfff3de, 0x35251e, 0x694d38, 0xffce76, 0x604225, 0xc08767, 0xffdaa0]),
];

pub fn valid_index(index: usize) -> usize {
    if index < THEMES.len() {
        index
    } else {
        0
    }
}

pub fn get(index: usize) -> Swatch {
    let (name, [ink, bar, edge, accent, soft, field, end]) = THEMES[valid_index(index)];
    let color = |rgb| slint::Color::from_argb_encoded(0xff000000 | rgb);
    Swatch {
        name: tr(name).into(),
        ink: color(ink),
        bar: color(bar),
        edge: color(edge),
        accent: color(accent),
        soft: color(soft),
        field: color(field),
        end: color(end),
    }
}

pub fn all() -> [Swatch; THEMES.len()] {
    std::array::from_fn(get)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: u32, b: u32) -> f64 {
        let channel = |byte: u32| {
            let x = (byte & 255) as f64 / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        let l = |v: u32| 0.2126 * channel(v >> 16) + 0.7152 * channel(v >> 8) + 0.0722 * channel(v);
        (l(a).max(l(b)) + 0.05) / (l(a).min(l(b)) + 0.05)
    }

    #[test]
    fn toolbar_contrast() {
        for (name, [ink, bar, _, accent, soft, ..]) in THEMES {
            assert!(contrast(ink, bar) >= 4.5, "{name}: text");
            assert!(
                contrast(accent, soft) >= 4.5,
                "{name}: {}",
                contrast(accent, soft)
            );
            assert!(contrast(accent, bar) >= 4.5, "{name}: check mark");
        }
    }

    #[test]
    fn stored_theme_indices() {
        assert_eq!(
            THEMES[..4].iter().map(|v| v.0).collect::<Vec<_>>(),
            ["Moon", "Dusk", "Teal", "Almond"]
        );
        for (i, (name, _)) in THEMES.iter().enumerate() {
            assert_eq!(get(i).name.as_str(), *name);
        }
        assert_eq!(valid_index(usize::MAX), 0);
    }
}
