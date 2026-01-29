//! CHIP-8 64x32 monochrome display.

pub const WIDTH: usize = 64;
pub const HEIGHT: usize = 32;

/// Packed display: each row is a 64-bit word (LSB is x=0).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Display {
    rows: [u64; HEIGHT],
}

impl Default for Display {
    fn default() -> Self {
        Self { rows: [0u64; HEIGHT] }
    }
}

impl Display {
    pub fn clear(&mut self) {
        self.rows = [0u64; HEIGHT];
    }

    pub fn rows(&self) -> &[u64; HEIGHT] {
        &self.rows
    }

    pub fn get(&self, x: usize, y: usize) -> bool {
        let x = x % WIDTH;
        let y = y % HEIGHT;
        ((self.rows[y] >> x) & 1) == 1
    }

    pub fn set(&mut self, x: usize, y: usize, v: bool) {
        let x = x % WIDTH;
        let y = y % HEIGHT;
        let mask = 1u64 << x;
        if v {
            self.rows[y] |= mask;
        } else {
            self.rows[y] &= !mask;
        }
    }

    /// XOR a pixel. Returns `true` if a collision occurred (pixel was 1 and becomes 0).
    pub fn xor_pixel(&mut self, x: usize, y: usize) -> bool {
        let x = x % WIDTH;
        let y = y % HEIGHT;
        let mask = 1u64 << x;
        let was_set = (self.rows[y] & mask) != 0;
        // toggle
        self.rows[y] ^= mask;
        // collision if we turned it off.
        was_set && (self.rows[y] & mask) == 0
    }

    /// Draws an `n`-byte sprite at position (x, y).
    /// Each sprite byte is drawn MSB -> LSB across 8 horizontal pixels.
    /// Returns (collision_flag, list_of_toggled_pixels).
    pub fn draw_sprite(
        &mut self,
        x: u8,
        y: u8,
        sprite: &[u8],
        toggled: &mut Vec<(u8, u8)>,
    ) -> bool {
        let mut collision = false;
        for (row_idx, &byte) in sprite.iter().enumerate() {
            let yy = (y as usize + row_idx) % HEIGHT;
            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte & mask) == 0 {
                    continue;
                }
                let xx = (x as usize + bit) % WIDTH;
                if self.xor_pixel(xx, yy) {
                    collision = true;
                }
                toggled.push((xx as u8, yy as u8));
            }
        }
        collision
    }
}
