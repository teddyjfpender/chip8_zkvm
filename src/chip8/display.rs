//! CHIP-8 display with SUPER-CHIP and XO-CHIP support.
//!
//! Supports:
//! - Standard mode: 64x32, 1 plane
//! - Hi-res mode: 128x64, 1-2 planes (XO-CHIP)

/// Standard display width.
pub const WIDTH_LORES: usize = 64;
/// Standard display height.
pub const HEIGHT_LORES: usize = 32;

/// Hi-res display width.
pub const WIDTH_HIRES: usize = 128;
/// Hi-res display height.
pub const HEIGHT_HIRES: usize = 64;

// Backward compatibility
pub const WIDTH: usize = WIDTH_LORES;
pub const HEIGHT: usize = HEIGHT_LORES;

/// Display plane storage.
/// Each row is stored as 2 u64 words (supporting up to 128 pixels wide).
#[derive(Clone, Debug, Eq, PartialEq)]
struct Plane {
    // rows[y][0] = bits 0-63, rows[y][1] = bits 64-127
    rows: [[u64; 2]; HEIGHT_HIRES],
}

impl Default for Plane {
    fn default() -> Self {
        Self { rows: [[0u64; 2]; HEIGHT_HIRES] }
    }
}

impl Plane {
    fn clear(&mut self) {
        self.rows = [[0u64; 2]; HEIGHT_HIRES];
    }

    fn get(&self, x: usize, y: usize, hires: bool) -> bool {
        let (w, h) = if hires { (WIDTH_HIRES, HEIGHT_HIRES) } else { (WIDTH_LORES, HEIGHT_LORES) };
        let x = x % w;
        let y = y % h;
        let word_idx = x / 64;
        let bit_idx = x % 64;
        ((self.rows[y][word_idx] >> bit_idx) & 1) == 1
    }

    fn set(&mut self, x: usize, y: usize, v: bool, hires: bool) {
        let (w, h) = if hires { (WIDTH_HIRES, HEIGHT_HIRES) } else { (WIDTH_LORES, HEIGHT_LORES) };
        let x = x % w;
        let y = y % h;
        let word_idx = x / 64;
        let bit_idx = x % 64;
        let mask = 1u64 << bit_idx;
        if v {
            self.rows[y][word_idx] |= mask;
        } else {
            self.rows[y][word_idx] &= !mask;
        }
    }

    fn xor_pixel(&mut self, x: usize, y: usize, hires: bool) -> bool {
        let (w, h) = if hires { (WIDTH_HIRES, HEIGHT_HIRES) } else { (WIDTH_LORES, HEIGHT_LORES) };
        let x = x % w;
        let y = y % h;
        let word_idx = x / 64;
        let bit_idx = x % 64;
        let mask = 1u64 << bit_idx;
        let was_set = (self.rows[y][word_idx] & mask) != 0;
        self.rows[y][word_idx] ^= mask;
        was_set && (self.rows[y][word_idx] & mask) == 0
    }

    fn scroll_down(&mut self, n: usize, hires: bool) {
        let h = if hires { HEIGHT_HIRES } else { HEIGHT_LORES };
        for y in (n..h).rev() {
            self.rows[y] = self.rows[y - n];
        }
        for y in 0..n.min(h) {
            self.rows[y] = [0, 0];
        }
    }

    fn scroll_up(&mut self, n: usize, hires: bool) {
        let h = if hires { HEIGHT_HIRES } else { HEIGHT_LORES };
        for y in 0..(h - n) {
            self.rows[y] = self.rows[y + n];
        }
        for y in (h - n)..h {
            self.rows[y] = [0, 0];
        }
    }

    fn scroll_right(&mut self, n: usize, hires: bool) {
        // Scroll right = image moves right, blank on left
        // Bit layout: bit 0 = x=0 (leftmost), bit N = x=N
        // Pixel at x goes to x+n, so bit i goes to bit i+n = LEFT shift
        let (w, h) = if hires { (WIDTH_HIRES, HEIGHT_HIRES) } else { (WIDTH_LORES, HEIGHT_LORES) };
        for y in 0..h {
            if w <= 64 {
                // For w=64, mask is all ones; for w<64, mask has w bits set
                let mask = if w == 64 { u64::MAX } else { (1u64 << w) - 1 };
                self.rows[y][0] = (self.rows[y][0] << n) & mask;
            } else {
                // Hi-res: bits flow from low word to high word
                let low = self.rows[y][0];
                let high = self.rows[y][1];
                self.rows[y][1] = (high << n) | (low >> (64 - n));
                self.rows[y][0] = low << n;
            }
        }
    }

    fn scroll_left(&mut self, n: usize, hires: bool) {
        // Scroll left = image moves left, blank on right
        // Pixel at x goes to x-n, so bit i goes to bit i-n = RIGHT shift
        let (w, h) = if hires { (WIDTH_HIRES, HEIGHT_HIRES) } else { (WIDTH_LORES, HEIGHT_LORES) };
        for y in 0..h {
            if w <= 64 {
                self.rows[y][0] >>= n;
            } else {
                // Hi-res: bits flow from high word to low word
                let low = self.rows[y][0];
                let high = self.rows[y][1];
                self.rows[y][0] = (low >> n) | (high << (64 - n));
                self.rows[y][1] = high >> n;
            }
        }
    }
}

/// Display with support for standard, SUPER-CHIP, and XO-CHIP modes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Display {
    /// Plane 0 (always active in standard mode).
    plane0: Plane,
    /// Plane 1 (XO-CHIP only).
    plane1: Plane,
    /// Hi-res mode (128x64) enabled.
    pub hires: bool,
    /// Active planes bitmask: 0b01 = plane0, 0b10 = plane1, 0b11 = both.
    pub active_planes: u8,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            plane0: Plane::default(),
            plane1: Plane::default(),
            hires: false,
            active_planes: 1, // Plane 0 only by default
        }
    }
}

impl Display {
    /// Get current display dimensions.
    pub fn dimensions(&self) -> (usize, usize) {
        if self.hires {
            (WIDTH_HIRES, HEIGHT_HIRES)
        } else {
            (WIDTH_LORES, HEIGHT_LORES)
        }
    }

    /// Clear display (clears active planes only in XO-CHIP, all in standard).
    pub fn clear(&mut self) {
        if self.active_planes & 1 != 0 {
            self.plane0.clear();
        }
        if self.active_planes & 2 != 0 {
            self.plane1.clear();
        }
    }

    /// Clear all planes unconditionally.
    pub fn clear_all(&mut self) {
        self.plane0.clear();
        self.plane1.clear();
    }

    /// Set hi-res mode (128x64).
    /// Per SUPER-CHIP/XO-CHIP spec, enabling hi-res (00FF) always clears the display.
    /// Disabling hi-res (00FE) also clears the display.
    pub fn set_hires(&mut self, hires: bool) {
        // Always clear when mode instruction is executed, not just on mode change.
        // Many games (like t8nks) rely on 00FF clearing the display even when already in hi-res.
        self.hires = hires;
        self.clear_all();
    }

    /// Select active drawing planes (XO-CHIP).
    pub fn set_plane(&mut self, mask: u8) {
        self.active_planes = mask & 0x03;
        if self.active_planes == 0 {
            self.active_planes = 1; // Default to plane 0 if invalid
        }
    }

    /// Get pixel value (combines planes).
    /// Returns 0-3: 0=both off, 1=plane0 only, 2=plane1 only, 3=both on.
    pub fn get_pixel(&self, x: usize, y: usize) -> u8 {
        let p0 = self.plane0.get(x, y, self.hires) as u8;
        let p1 = self.plane1.get(x, y, self.hires) as u8;
        p0 | (p1 << 1)
    }

    /// Get pixel from plane 0 only (for backward compatibility).
    pub fn get(&self, x: usize, y: usize) -> bool {
        self.plane0.get(x, y, self.hires)
    }

    /// Set pixel value on plane 0 (for backward compatibility).
    pub fn set(&mut self, x: usize, y: usize, v: bool) {
        self.plane0.set(x, y, v, self.hires);
    }

    /// Get rows from plane 0 (for backward compatibility with 64x32 display).
    /// Returns the first 32 rows, first 64 bits each.
    pub fn rows(&self) -> [u64; HEIGHT_LORES] {
        let mut result = [0u64; HEIGHT_LORES];
        for y in 0..HEIGHT_LORES {
            result[y] = self.plane0.rows[y][0];
        }
        result
    }

    /// XOR a pixel on plane 0 (for backward compatibility).
    pub fn xor_pixel(&mut self, x: usize, y: usize) -> bool {
        self.plane0.xor_pixel(x, y, self.hires)
    }

    /// Scroll display down by n pixels.
    pub fn scroll_down(&mut self, n: usize) {
        if self.active_planes & 1 != 0 {
            self.plane0.scroll_down(n, self.hires);
        }
        if self.active_planes & 2 != 0 {
            self.plane1.scroll_down(n, self.hires);
        }
    }

    /// Scroll display up by n pixels.
    pub fn scroll_up(&mut self, n: usize) {
        if self.active_planes & 1 != 0 {
            self.plane0.scroll_up(n, self.hires);
        }
        if self.active_planes & 2 != 0 {
            self.plane1.scroll_up(n, self.hires);
        }
    }

    /// Scroll display right by n pixels.
    pub fn scroll_right(&mut self, n: usize) {
        if self.active_planes & 1 != 0 {
            self.plane0.scroll_right(n, self.hires);
        }
        if self.active_planes & 2 != 0 {
            self.plane1.scroll_right(n, self.hires);
        }
    }

    /// Scroll display left by n pixels.
    pub fn scroll_left(&mut self, n: usize) {
        if self.active_planes & 1 != 0 {
            self.plane0.scroll_left(n, self.hires);
        }
        if self.active_planes & 2 != 0 {
            self.plane1.scroll_left(n, self.hires);
        }
    }

    /// Draws an n-byte sprite at position (x, y) on active planes.
    /// Returns (collision_flag, list_of_toggled_pixels).
    /// For XO-CHIP, sprite data is split across planes if both are active.
    pub fn draw_sprite(
        &mut self,
        x: u8,
        y: u8,
        sprite: &[u8],
        toggled: &mut Vec<(u8, u8)>,
    ) -> bool {
        let mut collision = false;
        let (w, h) = self.dimensions();

        for (row_idx, &byte) in sprite.iter().enumerate() {
            let yy = (y as usize + row_idx) % h;
            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte & mask) == 0 {
                    continue;
                }
                let xx = (x as usize + bit) % w;

                // XOR on active planes
                if self.active_planes & 1 != 0 {
                    if self.plane0.xor_pixel(xx, yy, self.hires) {
                        collision = true;
                    }
                }
                if self.active_planes & 2 != 0 {
                    if self.plane1.xor_pixel(xx, yy, self.hires) {
                        collision = true;
                    }
                }
                toggled.push((xx as u8, yy as u8));
            }
        }
        collision
    }

    /// Draw a 16x16 sprite (SUPER-CHIP).
    /// Reads 32 bytes: each row is 2 bytes (16 pixels).
    pub fn draw_sprite_16x16(
        &mut self,
        x: u8,
        y: u8,
        sprite: &[u8],
        toggled: &mut Vec<(u8, u8)>,
    ) -> bool {
        let mut collision = false;
        let (w, h) = self.dimensions();

        for row in 0..16 {
            if row * 2 + 1 >= sprite.len() {
                break;
            }
            let yy = (y as usize + row) % h;
            let byte_hi = sprite[row * 2];
            let byte_lo = sprite[row * 2 + 1];

            // First 8 pixels (from byte_hi)
            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte_hi & mask) != 0 {
                    let xx = (x as usize + bit) % w;
                    if self.active_planes & 1 != 0 {
                        if self.plane0.xor_pixel(xx, yy, self.hires) {
                            collision = true;
                        }
                    }
                    if self.active_planes & 2 != 0 {
                        if self.plane1.xor_pixel(xx, yy, self.hires) {
                            collision = true;
                        }
                    }
                    toggled.push((xx as u8, yy as u8));
                }
            }

            // Second 8 pixels (from byte_lo)
            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte_lo & mask) != 0 {
                    let xx = (x as usize + 8 + bit) % w;
                    if self.active_planes & 1 != 0 {
                        if self.plane0.xor_pixel(xx, yy, self.hires) {
                            collision = true;
                        }
                    }
                    if self.active_planes & 2 != 0 {
                        if self.plane1.xor_pixel(xx, yy, self.hires) {
                            collision = true;
                        }
                    }
                    toggled.push((xx as u8, yy as u8));
                }
            }
        }
        collision
    }

    /// Draw a 16x16 sprite for XO-CHIP with both planes active.
    /// Split format: bytes 0-31 = plane 0, bytes 32-63 = plane 1.
    pub fn draw_sprite_16x16_xochip(
        &mut self,
        x: u8,
        y: u8,
        sprite: &[u8],
        toggled: &mut Vec<(u8, u8)>,
    ) -> bool {
        let mut collision = false;
        let (w, h) = self.dimensions();

        // Plane 0: bytes 0-31 (16 rows × 2 bytes)
        for row in 0..16 {
            let idx = row * 2;
            if idx + 1 >= 32 || idx + 1 >= sprite.len() {
                break;
            }
            let yy = (y as usize + row) % h;
            let byte_hi = sprite[idx];
            let byte_lo = sprite[idx + 1];

            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte_hi & mask) != 0 {
                    let xx = (x as usize + bit) % w;
                    if self.plane0.xor_pixel(xx, yy, self.hires) {
                        collision = true;
                    }
                    toggled.push((xx as u8, yy as u8));
                }
            }
            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte_lo & mask) != 0 {
                    let xx = (x as usize + 8 + bit) % w;
                    if self.plane0.xor_pixel(xx, yy, self.hires) {
                        collision = true;
                    }
                    toggled.push((xx as u8, yy as u8));
                }
            }
        }

        // Plane 1: bytes 32-63 (16 rows × 2 bytes)
        for row in 0..16 {
            let idx = 32 + row * 2;
            if idx + 1 >= sprite.len() {
                break;
            }
            let yy = (y as usize + row) % h;
            let byte_hi = sprite[idx];
            let byte_lo = sprite[idx + 1];

            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte_hi & mask) != 0 {
                    let xx = (x as usize + bit) % w;
                    if self.plane1.xor_pixel(xx, yy, self.hires) {
                        collision = true;
                    }
                }
            }
            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte_lo & mask) != 0 {
                    let xx = (x as usize + 8 + bit) % w;
                    if self.plane1.xor_pixel(xx, yy, self.hires) {
                        collision = true;
                    }
                }
            }
        }
        collision
    }

    /// Draw sprite for XO-CHIP with split/planar format.
    /// Split format: first N bytes = plane 0, next N bytes = plane 1.
    /// NOTE: This is NOT used for regular sprites (n=1-15) - those use draw_sprite
    /// which draws the same data to all active planes. Split format is only for
    /// 16x16 sprites (use draw_sprite_16x16_xochip instead).
    #[allow(dead_code)]
    pub fn draw_sprite_xochip(
        &mut self,
        x: u8,
        y: u8,
        sprite: &[u8],
        height: usize,
        toggled: &mut Vec<(u8, u8)>,
    ) -> bool {
        let mut collision = false;
        let (w, h) = self.dimensions();
        let bytes_per_plane = height;

        // Plane 0: bytes 0 to height-1
        for row_idx in 0..height {
            if row_idx >= sprite.len() {
                break;
            }
            let yy = (y as usize + row_idx) % h;
            let byte = sprite[row_idx];
            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte & mask) != 0 {
                    let xx = (x as usize + bit) % w;
                    if self.plane0.xor_pixel(xx, yy, self.hires) {
                        collision = true;
                    }
                    toggled.push((xx as u8, yy as u8));
                }
            }
        }

        // Plane 1: bytes height to 2*height-1
        for row_idx in 0..height {
            let idx = bytes_per_plane + row_idx;
            if idx >= sprite.len() {
                break;
            }
            let yy = (y as usize + row_idx) % h;
            let byte = sprite[idx];
            for bit in 0..8 {
                let mask = 0x80u8 >> bit;
                if (byte & mask) != 0 {
                    let xx = (x as usize + bit) % w;
                    if self.plane1.xor_pixel(xx, yy, self.hires) {
                        collision = true;
                    }
                }
            }
        }
        collision
    }
}
