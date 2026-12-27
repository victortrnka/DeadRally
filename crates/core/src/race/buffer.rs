//! The race's drawing buffer as the original allocates it (`0x464F14`: 0x19400 bytes, used
//! from byte 512), rows 512 bytes apart, the picture shown from column 96; and its drawing
//! routines, taking offsets from the buffer's start as the original's do. A widescreen race's
//! rows are longer ([`Layout`]).

/// Bytes a row in the original's buffer.
pub(crate) const STRIDE: usize = 512;
/// The column the shown picture starts at, and as many are left right of it: what is drawn over
/// the picture's sides lands there, not in the next row's picture.
pub(crate) const LEFT: usize = 96;
/// The original's shown picture.
pub(crate) const WIDTH: usize = 320;
pub(crate) const HEIGHT: usize = 200;
/// The rows allocated (0x19400 bytes of 512 a row); offsets count from the second.
const ROWS: usize = 202;

/// How the buffer's rows lie, and what of them is shown: every offset and every limit of the
/// race's drawing comes from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    /// The shown picture's columns: the original's 320, more in a widescreen race.
    pub(crate) width: usize,
    /// Bytes a row.
    pub(crate) stride: usize,
}

impl Layout {
    /// The original's: 320 columns of rows 512 bytes apart.
    pub(crate) const ORIGINAL: Layout = Layout::new(WIDTH);

    pub(crate) const fn new(width: usize) -> Layout {
        Layout {
            width,
            stride: width + 2 * LEFT,
        }
    }

    /// The offset of the shown picture's column `x` on row `y`; either may lie outside it.
    pub(crate) fn at(self, x: i32, y: i32) -> i64 {
        i64::from(y) * self.stride as i64 + i64::from(x) + LEFT as i64
    }

    /// The offset here of the place at `offset` in the original's buffer, for the places the
    /// original gives as plain numbers.
    pub(crate) fn original(self, offset: i64) -> i64 {
        let row = offset.div_euclid(STRIDE as i64);
        row * self.stride as i64 + offset.rem_euclid(STRIDE as i64)
    }

    /// Whether a square of `side` pixels at (`x`, `y`) is shown whole, as the original checks
    /// it: one that touches the last column or row is not.
    pub(crate) fn shows(self, x: i32, y: i32, side: i32) -> bool {
        x >= 0 && x + side < self.width as i32 && y >= 0 && y + side < HEIGHT as i32
    }

    /// Whether (`x`, `y`) is less than `by` pixels outside the track's view, which starts at
    /// column `left`.
    pub(crate) fn near(self, (x, y): (i32, i32), left: i32, by: i32) -> bool {
        x > left - by && x < self.width as i32 + by && y > -by && y < HEIGHT as i32 + by
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Buffer {
    data: Vec<u8>,
    layout: Layout,
}

impl Default for Buffer {
    fn default() -> Buffer {
        Buffer::new(Layout::ORIGINAL)
    }
}

impl Buffer {
    pub(crate) fn new(layout: Layout) -> Buffer {
        Buffer {
            data: vec![0; ROWS * layout.stride],
            layout,
        }
    }

    pub(crate) fn layout(&self) -> Layout {
        self.layout
    }

    /// The byte at `offset` from the buffer's start, if inside its allocation.
    fn slot(&mut self, offset: i64) -> Option<&mut u8> {
        let at = usize::try_from(offset + self.layout.stride as i64).ok()?;
        self.data.get_mut(at)
    }

    /// The shown pixel at (`x`, `y`).
    pub(crate) fn pixel(&self, x: usize, y: usize) -> u8 {
        self.data[(y + 1) * self.layout.stride + LEFT + x]
    }

    /// The shown picture, row after row.
    pub(crate) fn picture(&self) -> Vec<u8> {
        self.columns(0, self.layout.width)
    }

    /// The shown picture's columns from `first` up to `end`, row after row.
    pub(crate) fn columns(&self, first: usize, end: usize) -> Vec<u8> {
        (0..HEIGHT)
            .flat_map(|y| (first..end).map(move |x| self.pixel(x, y)))
            .collect()
    }

    /// `copyBuffer2Screen` (0x43B0D0): `bytes` copied to `offset`.
    pub(crate) fn copy(&mut self, offset: i64, bytes: &[u8]) {
        for (index, &byte) in bytes.iter().enumerate() {
            if let Some(slot) = self.slot(offset + index as i64) {
                *slot = byte;
            }
        }
    }

    /// `drawInRaceImageToBuffer_43B160`: a `width` x `height` picture copied whole.
    pub(crate) fn draw_opaque(&mut self, image: &[u8], width: usize, height: usize, offset: i64) {
        for row in 0..height {
            let line = image.get(row * width..(row + 1) * width).unwrap_or(&[]);
            self.copy(offset + (row * self.layout.stride) as i64, line);
        }
    }

    /// `drawImageInRace_43B240`: a `width` x `height` picture, its 0 bytes left out.
    pub(crate) fn draw(&mut self, image: &[u8], width: usize, height: usize, offset: i64) {
        for row in 0..height {
            for column in 0..width {
                let byte = image.get(row * width + column).copied().unwrap_or(0);
                if byte != 0
                    && let Some(slot) =
                        self.slot(offset + (row * self.layout.stride + column) as i64)
                {
                    *slot = byte;
                }
            }
        }
    }

    /// `drawTurboBar_43B3A0`: in a `width` x `height` box, every byte of 0x40 or more painted
    /// `colour`.
    pub(crate) fn paint_lit(&mut self, offset: i64, width: i64, height: i64, colour: u8) {
        let stride = self.layout.stride as i64;
        for row in 0..height.max(0) {
            for column in 0..width.max(0) {
                if let Some(slot) = self.slot(offset + row * stride + column)
                    && *slot >= 0x40
                {
                    *slot = colour;
                }
            }
        }
    }

    /// A byte put at `offset`.
    pub(crate) fn put(&mut self, offset: i64, byte: u8) {
        if let Some(slot) = self.slot(offset) {
            *slot = byte;
        }
    }

    /// `sub_43D530`'s inner loop: the byte at `offset` turned through `table`.
    pub(crate) fn turn(&mut self, offset: i64, table: &[u8; 256]) {
        if let Some(slot) = self.slot(offset) {
            *slot = table[usize::from(*slot)];
        }
    }

    /// `drawWeaponsBar_43BEF0`: a `width` x `height` box filled with `colour`.
    pub(crate) fn fill(&mut self, offset: i64, width: i64, height: i64, colour: u8) {
        let stride = self.layout.stride as i64;
        for row in 0..height.max(0) {
            for column in 0..width.max(0) {
                if let Some(slot) = self.slot(offset + row * stride + column) {
                    *slot = colour;
                }
            }
        }
    }

    /// `sub_43C7E0`: a slanted line of 2-pixel steps from (`from`, 0) to (`to`, `rows`),
    /// painting bytes of 0x40 or more `colour`.
    pub(crate) fn slant(&mut self, offset: i64, from: i32, to: i32, rows: i32, colour: u8) {
        let step = (((to - from) << 8) / rows) as i64;
        let mut x = 0i64;
        for row in 0..rows.max(0) {
            x += step;
            let at = offset + row as i64 * self.layout.stride as i64 + (x >> 8);
            for dx in 0..2 {
                if let Some(slot) = self.slot(at + dx)
                    && *slot >= 0x40
                {
                    *slot = colour;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's layout is 0x464F14's: rows 512 bytes apart, 0x19400 bytes in all, and its
    /// plain offsets stay what they are; any other number would move every classic picture.
    #[test]
    fn the_original_s_layout_is_the_original_s() {
        let layout = Layout::ORIGINAL;
        assert_eq!((layout.width, layout.stride), (320, STRIDE));
        assert_eq!(Buffer::default().data.len(), 0x19400);
        for offset in [0x60, 0x7A4, 0xD020, 46_133] {
            assert_eq!(layout.original(offset), offset);
        }
        assert_eq!(layout.at(-4, -4), 0x60 - 0x804);
    }

    /// In a widescreen race the HUD, placed by the original's plain offsets, stays where it is
    /// on the screen though the rows are longer.
    #[test]
    fn the_original_s_places_keep_their_column_and_row_in_a_wide_buffer() {
        let wide = Layout::new(424);
        for (x, y) in [(0, 0), (4, 7), (63, 199)] {
            let original = Layout::ORIGINAL.at(x, y);
            assert_eq!(wide.original(original), wide.at(x, y), "({x}, {y})");
        }
    }

    /// A sprite half off a wide picture's right must not come out at the left of the next row:
    /// it lands in the margin, and its other half shows.
    #[test]
    fn a_sprite_across_a_wide_picture_s_side_stays_on_its_side() {
        let layout = Layout::new(424);
        let mut buffer = Buffer::new(layout);
        buffer.draw(&[7; 40 * 40], 40, 40, layout.at(404, 10));
        let picture = buffer.picture();
        for (at, &pixel) in picture.iter().enumerate() {
            let (x, y) = (at % 424, at / 424);
            let inside = x >= 404 && (10..50).contains(&y);
            assert_eq!(pixel == 7, inside, "({x}, {y})");
        }
    }
}
