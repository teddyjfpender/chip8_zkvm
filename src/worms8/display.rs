//! WORMS-8 Display System - 320×200 indexed color graphics.
//!
//! The display provides VGA-style indexed color graphics, a major upgrade from
//! CHIP-8's 1-bit 64×32 display.
//!
//! # Display Specifications
//!
//! | Property       | Value                    |
//! |----------------|--------------------------|
//! | Resolution     | 320×200 pixels           |
//! | Color Depth    | 8-bit indexed (256 colors) |
//! | Pixel Format   | 1 byte per pixel         |
//! | Buffer Size    | 64,000 bytes             |
//! | Memory Address | 0x10000-0x1F9FF          |
//!
//! # Default Palette
//!
//! The display initializes with a VGA-inspired palette:
//!
//! | Range     | Colors                        | Use Case        |
//! |-----------|-------------------------------|-----------------|
//! | 0-15      | EGA system colors             | UI, text        |
//! | 16-47     | Sky gradient (light→dark blue)| Background      |
//! | 48-111    | Earth tones (brown shades)    | Terrain         |
//! | 112-143   | Water blues                   | Water           |
//! | 144-175   | Explosion (yellow→red)        | Effects         |
//! | 176-191   | Team colors (4 teams × 4 shades) | Worms       |
//! | 192-255   | Reserved                      | Custom          |
//!
//! ## EGA System Colors (0-15)
//!
//! ```text
//! 0:  Black          8:  Dark Gray
//! 1:  Blue           9:  Light Blue
//! 2:  Green         10:  Light Green
//! 3:  Cyan          11:  Light Cyan
//! 4:  Red           12:  Light Red
//! 5:  Magenta       13:  Light Magenta
//! 6:  Brown         14:  Yellow
//! 7:  Light Gray    15:  White
//! ```
//!
//! # Drawing Primitives
//!
//! The display provides hardware-accelerated drawing operations:
//!
//! ## Points
//! ```
//! use chip8_stwo_vm::worms8::display::Display;
//!
//! let mut display = Display::new();
//! display.set_pixel(100, 50, 15);  // White pixel at (100, 50)
//! let color = display.get_pixel(100, 50);  // Read back color
//! ```
//!
//! ## Lines (Bresenham's Algorithm)
//! ```
//! use chip8_stwo_vm::worms8::display::Display;
//!
//! let mut display = Display::new();
//! display.line(0, 0, 100, 50, 7);       // Diagonal line
//! display.hline(10, 50, 25, 4);         // Horizontal line
//! display.vline(30, 10, 40, 4);         // Vertical line
//! ```
//!
//! ## Shapes
//! ```
//! use chip8_stwo_vm::worms8::display::Display;
//!
//! let mut display = Display::new();
//! display.rect(10, 10, 50, 30, 2);      // Filled rectangle
//! display.circle(100, 100, 20, 4);      // Circle outline
//! display.fill_circle(200, 100, 15, 5); // Filled circle
//! ```
//!
//! ## Flood Fill
//! ```
//! use chip8_stwo_vm::worms8::display::Display;
//!
//! let mut display = Display::new();
//! // Draw a box
//! display.hline(10, 30, 10, 1);
//! display.hline(10, 30, 30, 1);
//! display.vline(10, 10, 30, 1);
//! display.vline(30, 10, 30, 1);
//! // Fill inside
//! display.flood_fill(20, 20, 5);
//! ```
//!
//! ## Sprite Blitting
//! ```
//! use chip8_stwo_vm::worms8::display::Display;
//!
//! let mut display = Display::new();
//! let sprite = [1, 2, 3, 4, 5, 6, 7, 8, 9]; // 3×3 sprite
//! display.blit(&sprite, 50, 50, 3, 3, Some(0)); // Blit with transparency
//! ```
//!
//! # Dirty Tracking
//!
//! The display tracks when changes occur for efficient rendering:
//!
//! ```
//! use chip8_stwo_vm::worms8::display::Display;
//!
//! let mut display = Display::new();
//! display.clear_dirty();
//! assert!(!display.is_dirty());
//!
//! display.set_pixel(0, 0, 1);
//! assert!(display.is_dirty());  // Changed!
//! ```
//!
//! # Output Formats
//!
//! The display can be converted for various rendering backends:
//!
//! - `to_rgba()`: RGBA buffer (4 bytes/pixel) for generic rendering
//! - `to_u32_buffer()`: 0xRRGGBB format for minifb window library
//! - `pixels()`: Raw palette indices for custom processing

/// Display width in pixels.
pub const WIDTH: usize = 320;
/// Display height in pixels.
pub const HEIGHT: usize = 200;
/// Total pixels in the display.
pub const PIXEL_COUNT: usize = WIDTH * HEIGHT;

/// WORMS-8 display with 320×200 indexed color pixels.
#[derive(Clone)]
pub struct Display {
    /// Pixel buffer (each byte is a palette index 0-255).
    pixels: Vec<u8>,
    /// Default palette (256 RGB entries).
    palette: Vec<u8>,
    /// Dirty flag (set when display changes).
    dirty: bool,
}

impl Default for Display {
    fn default() -> Self {
        Self::new()
    }
}

impl Display {
    /// Create a new display with default palette.
    pub fn new() -> Self {
        let mut display = Self {
            pixels: vec![0u8; PIXEL_COUNT],
            palette: vec![0u8; 768], // 256 × 3 (RGB)
            dirty: true,
        };
        display.init_default_palette();
        display
    }

    /// Initialize the default VGA-like palette.
    fn init_default_palette(&mut self) {
        // System colors (0-15): Standard EGA palette
        let ega_colors: [(u8, u8, u8); 16] = [
            (0, 0, 0),       // 0: Black
            (0, 0, 170),     // 1: Blue
            (0, 170, 0),     // 2: Green
            (0, 170, 170),   // 3: Cyan
            (170, 0, 0),     // 4: Red
            (170, 0, 170),   // 5: Magenta
            (170, 85, 0),    // 6: Brown
            (170, 170, 170), // 7: Light gray
            (85, 85, 85),    // 8: Dark gray
            (85, 85, 255),   // 9: Light blue
            (85, 255, 85),   // 10: Light green
            (85, 255, 255),  // 11: Light cyan
            (255, 85, 85),   // 12: Light red
            (255, 85, 255),  // 13: Light magenta
            (255, 255, 85),  // 14: Yellow
            (255, 255, 255), // 15: White
        ];
        for (i, (r, g, b)) in ega_colors.iter().enumerate() {
            self.set_palette_entry(i as u8, *r, *g, *b);
        }

        // Sky gradient (16-47): Light blue to dark blue
        for i in 0..32 {
            let r = 135 - (i as u8 * 3);
            let g = 206 - (i as u8 * 4);
            let b = 235 - (i as u8 * 2);
            self.set_palette_entry(16 + i as u8, r, g, b);
        }

        // Terrain palette (48-111): Brown/earth tones
        for i in 0..64 {
            let depth = i as u8;
            let r = 139 - depth;
            let g = 69 - (depth / 2);
            let b = 19;
            self.set_palette_entry(48 + i as u8, r, g, b);
        }

        // Water palette (112-143): Blue shades
        for i in 0..32 {
            let depth = i as u8;
            let r = 30 - (depth / 2);
            let g = 100 - depth;
            let b = 200 - depth;
            self.set_palette_entry(112 + i as u8, r, g, b);
        }

        // Explosion palette (144-175): Yellow to red
        for i in 0..32 {
            let phase = i as u8;
            let r = 255;
            let g = 255 - (phase * 8).min(255);
            let b = 0;
            self.set_palette_entry(144 + i as u8, r, g, b);
        }

        // Sprite/worm colors (176-223)
        // Team 1: Pink (176-179)
        for i in 0..4 {
            let shade = 200 + (i as u8 * 10);
            self.set_palette_entry(176 + i as u8, shade, 100, shade);
        }
        // Team 2: Blue (180-183)
        for i in 0..4 {
            let shade = 100 + (i as u8 * 30);
            self.set_palette_entry(180 + i as u8, shade, shade, 200);
        }
        // Team 3: Green (184-187)
        for i in 0..4 {
            let shade = 100 + (i as u8 * 30);
            self.set_palette_entry(184 + i as u8, shade, 200, shade);
        }
        // Team 4: Yellow (188-191)
        for i in 0..4 {
            let shade = 200 + (i as u8 * 10);
            self.set_palette_entry(188 + i as u8, shade, shade, 0);
        }
    }

    /// Set a palette entry (0-255) to an RGB color.
    pub fn set_palette_entry(&mut self, index: u8, r: u8, g: u8, b: u8) {
        let base = (index as usize) * 3;
        if base + 2 < self.palette.len() {
            self.palette[base] = r;
            self.palette[base + 1] = g;
            self.palette[base + 2] = b;
        }
    }

    /// Get a palette entry's RGB color.
    pub fn get_palette_entry(&self, index: u8) -> (u8, u8, u8) {
        let base = (index as usize) * 3;
        if base + 2 < self.palette.len() {
            (self.palette[base], self.palette[base + 1], self.palette[base + 2])
        } else {
            (0, 0, 0)
        }
    }

    /// Get the raw palette data (768 bytes).
    pub fn palette(&self) -> &[u8] {
        &self.palette
    }

    /// Get mutable palette data.
    pub fn palette_mut(&mut self) -> &mut [u8] {
        &mut self.palette
    }

    /// Clear the display to a specific color index.
    pub fn clear(&mut self, color: u8) {
        self.pixels.fill(color);
        self.dirty = true;
    }

    /// Get a pixel's color index.
    #[inline]
    pub fn get_pixel(&self, x: u16, y: u16) -> u8 {
        if (x as usize) < WIDTH && (y as usize) < HEIGHT {
            self.pixels[(y as usize) * WIDTH + (x as usize)]
        } else {
            0
        }
    }

    /// Set a pixel's color index. Returns previous value.
    #[inline]
    pub fn set_pixel(&mut self, x: u16, y: u16, color: u8) -> u8 {
        if (x as usize) < WIDTH && (y as usize) < HEIGHT {
            let idx = (y as usize) * WIDTH + (x as usize);
            let prev = self.pixels[idx];
            self.pixels[idx] = color;
            self.dirty = true;
            prev
        } else {
            0
        }
    }

    /// Draw a horizontal line. Returns number of pixels changed.
    pub fn hline(&mut self, x1: u16, x2: u16, y: u16, color: u8) -> usize {
        if y as usize >= HEIGHT {
            return 0;
        }

        let start = (x1.min(x2) as usize).min(WIDTH - 1);
        let end = (x1.max(x2) as usize).min(WIDTH - 1);
        let row_offset = (y as usize) * WIDTH;

        let mut changed = 0;
        for x in start..=end {
            let idx = row_offset + x;
            if self.pixels[idx] != color {
                self.pixels[idx] = color;
                changed += 1;
            }
        }

        if changed > 0 {
            self.dirty = true;
        }
        changed
    }

    /// Draw a vertical line. Returns number of pixels changed.
    pub fn vline(&mut self, x: u16, y1: u16, y2: u16, color: u8) -> usize {
        if x as usize >= WIDTH {
            return 0;
        }

        let start = (y1.min(y2) as usize).min(HEIGHT - 1);
        let end = (y1.max(y2) as usize).min(HEIGHT - 1);
        let col = x as usize;

        let mut changed = 0;
        for y in start..=end {
            let idx = y * WIDTH + col;
            if self.pixels[idx] != color {
                self.pixels[idx] = color;
                changed += 1;
            }
        }

        if changed > 0 {
            self.dirty = true;
        }
        changed
    }

    /// Draw a line using Bresenham's algorithm.
    pub fn line(&mut self, x1: i16, y1: i16, x2: i16, y2: i16, color: u8) -> usize {
        let dx = (x2 - x1).abs();
        let dy = -(y2 - y1).abs();
        let sx: i16 = if x1 < x2 { 1 } else { -1 };
        let sy: i16 = if y1 < y2 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut x = x1;
        let mut y = y1;

        let mut changed = 0;
        loop {
            if x >= 0 && y >= 0 && (x as usize) < WIDTH && (y as usize) < HEIGHT {
                let idx = (y as usize) * WIDTH + (x as usize);
                if self.pixels[idx] != color {
                    self.pixels[idx] = color;
                    changed += 1;
                }
            }

            if x == x2 && y == y2 {
                break;
            }

            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }

        if changed > 0 {
            self.dirty = true;
        }
        changed
    }

    /// Draw a filled rectangle.
    pub fn rect(&mut self, x: u16, y: u16, w: u16, h: u16, color: u8) -> usize {
        let mut changed = 0;
        for dy in 0..h {
            let py = y.saturating_add(dy);
            if py as usize >= HEIGHT {
                break;
            }
            changed += self.hline(x, x.saturating_add(w.saturating_sub(1)), py, color);
        }
        changed
    }

    /// Draw a circle outline using midpoint algorithm.
    pub fn circle(&mut self, cx: i16, cy: i16, radius: i16, color: u8) -> usize {
        if radius <= 0 {
            return 0;
        }

        let mut x = radius;
        let mut y = 0i16;
        let mut err = 0i16;

        let mut changed = 0;
        while x >= y {
            // Draw 8 octants
            changed += self.plot_circle_points(cx, cy, x, y, color);

            y += 1;
            if err <= 0 {
                err += 2 * y + 1;
            }
            if err > 0 {
                x -= 1;
                err -= 2 * x + 1;
            }
        }
        changed
    }

    fn plot_circle_points(&mut self, cx: i16, cy: i16, x: i16, y: i16, color: u8) -> usize {
        let mut changed = 0;
        let points = [
            (cx + x, cy + y),
            (cx - x, cy + y),
            (cx + x, cy - y),
            (cx - x, cy - y),
            (cx + y, cy + x),
            (cx - y, cy + x),
            (cx + y, cy - x),
            (cx - y, cy - x),
        ];

        for (px, py) in points {
            if px >= 0 && py >= 0 && (px as usize) < WIDTH && (py as usize) < HEIGHT {
                let idx = (py as usize) * WIDTH + (px as usize);
                if self.pixels[idx] != color {
                    self.pixels[idx] = color;
                    changed += 1;
                }
            }
        }
        changed
    }

    /// Draw a filled circle.
    pub fn fill_circle(&mut self, cx: i16, cy: i16, radius: i16, color: u8) -> usize {
        if radius <= 0 {
            return 0;
        }

        let mut changed = 0;
        let r2 = (radius * radius) as i32;

        for dy in -radius..=radius {
            let py = cy + dy;
            if py < 0 || py as usize >= HEIGHT {
                continue;
            }

            // Calculate horizontal span at this y
            let dy2 = (dy * dy) as i32;
            let dx = ((r2 - dy2) as f32).sqrt() as i16;

            let x1 = (cx - dx).max(0) as u16;
            let x2 = (cx + dx).min(WIDTH as i16 - 1).max(0) as u16;

            changed += self.hline(x1, x2, py as u16, color);
        }
        changed
    }

    /// Flood fill from a starting point.
    pub fn flood_fill(&mut self, start_x: u16, start_y: u16, color: u8) -> usize {
        if start_x as usize >= WIDTH || start_y as usize >= HEIGHT {
            return 0;
        }

        let target_color = self.get_pixel(start_x, start_y);
        if target_color == color {
            return 0; // Already the target color
        }

        let mut stack = vec![(start_x, start_y)];
        let mut changed = 0;

        while let Some((x, y)) = stack.pop() {
            if x as usize >= WIDTH || y as usize >= HEIGHT {
                continue;
            }

            let current = self.get_pixel(x, y);
            if current != target_color {
                continue;
            }

            self.set_pixel(x, y, color);
            changed += 1;

            // Add neighbors
            if x > 0 {
                stack.push((x - 1, y));
            }
            if x < WIDTH as u16 - 1 {
                stack.push((x + 1, y));
            }
            if y > 0 {
                stack.push((x, y - 1));
            }
            if y < HEIGHT as u16 - 1 {
                stack.push((x, y + 1));
            }
        }

        changed
    }

    /// Blit a sprite from memory. Returns number of pixels changed.
    /// Sprite data is stored as raw palette indices, row by row.
    pub fn blit(&mut self, src: &[u8], x: u16, y: u16, w: u8, h: u8, transparent: Option<u8>) -> usize {
        let mut changed = 0;

        for row in 0..h as usize {
            let py = y as usize + row;
            if py >= HEIGHT {
                break;
            }

            for col in 0..w as usize {
                let px = x as usize + col;
                if px >= WIDTH {
                    break;
                }

                let src_idx = row * (w as usize) + col;
                if src_idx >= src.len() {
                    break;
                }

                let color = src[src_idx];

                // Skip transparent pixels
                if let Some(trans) = transparent {
                    if color == trans {
                        continue;
                    }
                }

                let dst_idx = py * WIDTH + px;
                if self.pixels[dst_idx] != color {
                    self.pixels[dst_idx] = color;
                    changed += 1;
                }
            }
        }

        if changed > 0 {
            self.dirty = true;
        }
        changed
    }

    /// Check if display is dirty (has changed since last check).
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Clear the dirty flag.
    pub fn clear_dirty(&mut self) {
        self.dirty = false;
    }

    /// Get raw pixel buffer for rendering.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Get mutable pixel buffer.
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        self.dirty = true;
        &mut self.pixels
    }

    /// Convert to RGBA buffer for display.
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(PIXEL_COUNT * 4);
        for &idx in &self.pixels {
            let (r, g, b) = self.get_palette_entry(idx);
            rgba.push(r);
            rgba.push(g);
            rgba.push(b);
            rgba.push(255); // Alpha
        }
        rgba
    }

    /// Convert to u32 buffer (0xRRGGBB format for minifb).
    pub fn to_u32_buffer(&self) -> Vec<u32> {
        self.pixels
            .iter()
            .map(|&idx| {
                let (r, g, b) = self.get_palette_entry(idx);
                ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_display_dimensions() {
        let display = Display::new();
        assert_eq!(display.pixels.len(), WIDTH * HEIGHT);
    }

    #[test]
    fn test_clear() {
        let mut display = Display::new();
        display.clear(42);
        assert!(display.pixels.iter().all(|&p| p == 42));
    }

    #[test]
    fn test_get_set_pixel() {
        let mut display = Display::new();
        display.set_pixel(10, 20, 100);
        assert_eq!(display.get_pixel(10, 20), 100);
    }

    #[test]
    fn test_get_pixel_out_of_bounds() {
        let display = Display::new();
        assert_eq!(display.get_pixel(500, 500), 0);
    }

    #[test]
    fn test_set_pixel_out_of_bounds() {
        let mut display = Display::new();
        let prev = display.set_pixel(500, 500, 100);
        assert_eq!(prev, 0);
        // Should not crash
    }

    #[test]
    fn test_palette_entry() {
        let mut display = Display::new();
        display.set_palette_entry(100, 255, 128, 64);
        assert_eq!(display.get_palette_entry(100), (255, 128, 64));
    }

    #[test]
    fn test_hline() {
        let mut display = Display::new();
        let changed = display.hline(10, 20, 50, 5);
        assert_eq!(changed, 11); // 10, 11, ..., 20 = 11 pixels

        for x in 10..=20 {
            assert_eq!(display.get_pixel(x, 50), 5);
        }
    }

    #[test]
    fn test_vline() {
        let mut display = Display::new();
        let changed = display.vline(50, 10, 20, 5);
        assert_eq!(changed, 11);

        for y in 10..=20 {
            assert_eq!(display.get_pixel(50, y), 5);
        }
    }

    #[test]
    fn test_line_horizontal() {
        let mut display = Display::new();
        display.line(0, 0, 10, 0, 7);
        for x in 0..=10 {
            assert_eq!(display.get_pixel(x, 0), 7);
        }
    }

    #[test]
    fn test_line_vertical() {
        let mut display = Display::new();
        display.line(0, 0, 0, 10, 7);
        for y in 0..=10 {
            assert_eq!(display.get_pixel(0, y), 7);
        }
    }

    #[test]
    fn test_line_diagonal() {
        let mut display = Display::new();
        display.line(0, 0, 10, 10, 7);
        // Diagonal line should touch corners
        assert_eq!(display.get_pixel(0, 0), 7);
        assert_eq!(display.get_pixel(10, 10), 7);
    }

    #[test]
    fn test_rect() {
        let mut display = Display::new();
        display.rect(10, 10, 5, 5, 3);

        // Check corners
        assert_eq!(display.get_pixel(10, 10), 3);
        assert_eq!(display.get_pixel(14, 10), 3);
        assert_eq!(display.get_pixel(10, 14), 3);
        assert_eq!(display.get_pixel(14, 14), 3);

        // Check outside
        assert_eq!(display.get_pixel(15, 15), 0);
    }

    #[test]
    fn test_circle_small() {
        let mut display = Display::new();
        display.circle(50, 50, 5, 2);

        // Check that some pixels on the circle are set
        // (exact positions depend on midpoint algorithm)
        assert_eq!(display.get_pixel(55, 50), 2); // Right
        assert_eq!(display.get_pixel(45, 50), 2); // Left
        assert_eq!(display.get_pixel(50, 55), 2); // Bottom
        assert_eq!(display.get_pixel(50, 45), 2); // Top
    }

    #[test]
    fn test_fill_circle() {
        let mut display = Display::new();
        display.fill_circle(50, 50, 3, 5);

        // Center should be filled
        assert_eq!(display.get_pixel(50, 50), 5);
        // Points within radius should be filled
        assert_eq!(display.get_pixel(51, 50), 5);
        assert_eq!(display.get_pixel(50, 51), 5);
    }

    #[test]
    fn test_flood_fill() {
        let mut display = Display::new();

        // Draw a box
        display.hline(10, 20, 10, 1);
        display.hline(10, 20, 20, 1);
        display.vline(10, 10, 20, 1);
        display.vline(20, 10, 20, 1);

        // Fill inside the box
        let changed = display.flood_fill(15, 15, 5);
        assert!(changed > 0);
        assert_eq!(display.get_pixel(15, 15), 5);

        // Border should be unchanged
        assert_eq!(display.get_pixel(10, 10), 1);
    }

    #[test]
    fn test_flood_fill_same_color() {
        let mut display = Display::new();
        display.clear(0);

        // Fill with same color should do nothing
        let changed = display.flood_fill(50, 50, 0);
        assert_eq!(changed, 0);
    }

    #[test]
    fn test_blit() {
        let mut display = Display::new();

        // 3x2 sprite
        let sprite = [1, 2, 3, 4, 5, 6];
        display.blit(&sprite, 10, 10, 3, 2, None);

        assert_eq!(display.get_pixel(10, 10), 1);
        assert_eq!(display.get_pixel(11, 10), 2);
        assert_eq!(display.get_pixel(12, 10), 3);
        assert_eq!(display.get_pixel(10, 11), 4);
        assert_eq!(display.get_pixel(11, 11), 5);
        assert_eq!(display.get_pixel(12, 11), 6);
    }

    #[test]
    fn test_blit_with_transparency() {
        let mut display = Display::new();
        display.clear(99); // Fill with color 99

        // Sprite with transparent pixels (color 0)
        let sprite = [0, 1, 0, 1, 0, 1];
        display.blit(&sprite, 10, 10, 3, 2, Some(0));

        // Transparent pixels should keep background
        assert_eq!(display.get_pixel(10, 10), 99);
        assert_eq!(display.get_pixel(11, 10), 1);
        assert_eq!(display.get_pixel(12, 10), 99);
    }

    #[test]
    fn test_dirty_flag() {
        let mut display = Display::new();
        display.clear_dirty();
        assert!(!display.is_dirty());

        display.set_pixel(0, 0, 1);
        assert!(display.is_dirty());

        display.clear_dirty();
        assert!(!display.is_dirty());
    }

    #[test]
    fn test_to_rgba() {
        let mut display = Display::new();
        display.set_palette_entry(5, 100, 150, 200);
        display.set_pixel(0, 0, 5);

        let rgba = display.to_rgba();

        // First pixel (index 0) should match palette entry 5
        assert_eq!(rgba[0], 100); // R
        assert_eq!(rgba[1], 150); // G
        assert_eq!(rgba[2], 200); // B
        assert_eq!(rgba[3], 255); // A
    }

    #[test]
    fn test_to_u32_buffer() {
        let mut display = Display::new();
        display.set_palette_entry(5, 0x12, 0x34, 0x56);
        display.set_pixel(0, 0, 5);

        let buffer = display.to_u32_buffer();
        assert_eq!(buffer[0], 0x00123456);
    }
}
