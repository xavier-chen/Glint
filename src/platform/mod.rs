#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(any(windows, target_os = "macos"))]
mod desktop;
#[cfg(any(windows, target_os = "macos"))]
pub use desktop::*;

pub struct Capture {
    pub path: std::path::PathBuf,
    #[allow(dead_code)]
    pub temp: Option<tempfile::TempDir>,
}
impl Capture {
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

// White strokes and sparkle on a rounded indigo tile. Icons use RGBA on
// Windows and macOS and network byte-order ARGB on the Linux tray.
fn icon(argb: bool) -> Vec<u8> {
    let mut out = Vec::new();
    for y in 0..32i32 {
        for x in 0..32i32 {
            let r = (x - x.clamp(8, 23)).pow(2) + (y - y.clamp(8, 23)).pow(2);
            let (r, g, b, a) = if r > 62 {
                (0, 0, 0, 0)
            } else if (x >= 6
                && (((7..=10).contains(&y) && x < 24)
                    || ((14..=16).contains(&y) && x < 16)
                    || ((21..=23).contains(&y) && x < 13)))
                || (x - 22).abs() * 7 + (y - 20).abs() * 6 <= 42
            {
                (255, 255, 255, 255)
            } else {
                (121 - y as u8, 96 - y as u8, 232, 255)
            };
            out.extend(if argb { [a, r, g, b] } else { [r, g, b, a] });
        }
    }
    out
}
