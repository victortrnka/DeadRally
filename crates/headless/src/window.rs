//! A frame as the original's window shows it with `-window -nogl`, so it can be compared with
//! the reference runner's screenshots (spec M1a §8 and §9, M7): the window is always 640x480
//! and its software path is `Frame::write_window_rgba`. (Its default OpenGL path stretches
//! 320x200 over the whole window instead, as DeadRally's frontend does without `-nogl`.)

use deadrally_core::host::letterbox;
use deadrally_core::{Frame, WINDOW_HEIGHT, WINDOW_WIDTH};

use crate::rgb::Rgb;

pub const WIDTH: u32 = WINDOW_WIDTH;
pub const HEIGHT: u32 = WINDOW_HEIGHT;

/// The window's picture of `frame`, smoothed as `-smooth` smooths it when `smooth`.
pub fn present(frame: &Frame<'_>, smooth: bool) -> Result<Rgb, String> {
    let mut rgba = vec![0; (WIDTH * HEIGHT * 4) as usize];
    frame.write_window_rgba(smooth, &mut rgba)?;
    Ok(Rgb {
        width: WIDTH,
        height: HEIGHT,
        pixels: rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, _]| [r, g, b])
            .collect(),
    })
}

/// `frame` as DeadRally's frontend shows it, unsmoothed, on a `screen` of this size: scaled to
/// its aspect, black round it.
pub fn on_screen(frame: &Frame<'_>, screen: (u32, u32)) -> Rgb {
    let view = letterbox(screen.0, screen.1, frame.aspect);
    let mut rgba = vec![0; frame.pixels.len() * 4];
    frame.write_rgba(&mut rgba);
    let mut pixels = vec![0; (screen.0 * screen.1 * 3) as usize];
    for y in 0..view.height {
        for x in 0..view.width {
            let from = y * frame.height / view.height * frame.width + x * frame.width / view.width;
            let to = ((view.y + y) * screen.0 + view.x + x) as usize * 3;
            pixels[to..to + 3].copy_from_slice(&rgba[from as usize * 4..][..3]);
        }
    }
    Rgb {
        width: screen.0,
        height: screen.1,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_frame_fills_a_screen_of_its_shape() {
        // A picture checked by eye at the wrong shape would hide a race that is stretched.
        let mut palette = [[0; 3]; 256];
        palette[7] = [1, 2, 3];
        let pixels = vec![7; 384 * 200];
        let frame = Frame {
            width: 384,
            height: 200,
            pixels: &pixels,
            palette: &palette,
            aspect: (384 * 5, 200 * 6),
        };
        let shown = on_screen(&frame, (960, 600));
        assert!(shown.pixels.chunks(3).all(|rgb| rgb == [4, 8, 12]));
        let shown = on_screen(&frame, (1000, 600));
        assert_eq!(shown.pixels[..3], [0, 0, 0], "a bar at the side");
        assert_eq!(shown.pixels[20 * 3..][..3], [4, 8, 12]);
    }

    #[test]
    fn the_picture_is_the_windows_without_alpha() {
        // The screenshots are RGB; a stray alpha byte would shift every pixel after the first.
        let mut palette = [[0; 3]; 256];
        palette[7] = [1, 2, 3];
        let pixels = vec![7; 640 * 480];
        let frame = Frame {
            width: 640,
            height: 480,
            pixels: &pixels,
            palette: &palette,
            aspect: (4, 3),
        };
        let window = present(&frame, false).unwrap();
        assert_eq!(window.pixels.len(), 640 * 480 * 3);
        assert_eq!(window.pixels[..6], [4, 8, 12, 4, 8, 12]);
    }
}
