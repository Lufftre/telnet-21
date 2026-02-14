use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color as RColor, Style};

/// RGBA color with alpha channel.
/// `a = 0` means transparent (show terminal background), `a = 255` means opaque.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn transparent() -> Self {
        Self {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        }
    }

    pub fn is_transparent(self) -> bool {
        self.a == 0
    }

    /// Alpha-blend `self` over `bg` at the given alpha level.
    pub fn blend(self, bg: Color, alpha: u8) -> Color {
        let a = alpha as u16;
        let ia = 255 - a;
        let (br, bg_g, bb) = if bg.is_transparent() {
            (0u16, 0u16, 0u16)
        } else {
            (bg.r as u16, bg.g as u16, bg.b as u16)
        };
        Color {
            r: ((self.r as u16 * a + br * ia) / 255) as u8,
            g: ((self.g as u16 * a + bg_g * ia) / 255) as u8,
            b: ((self.b as u16 * a + bb * ia) / 255) as u8,
            a: 255,
        }
    }

    fn to_ratatui(self) -> RColor {
        RColor::Rgb(self.r, self.g, self.b)
    }
}

/// Pixel framebuffer at 2× vertical resolution (each terminal row = 2 pixel rows).
pub struct PixelBuffer {
    width: usize,
    height: usize,
    pixels: Vec<Color>,
}

impl PixelBuffer {
    /// Create a new pixel buffer filled with transparent pixels.
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![Color::transparent(); width * height],
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Set a pixel at (x, y). Out-of-bounds writes are silently ignored.
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, color: Color) {
        if x >= 0 && y >= 0 {
            let (ux, uy) = (x as usize, y as usize);
            if ux < self.width && uy < self.height {
                self.pixels[uy * self.width + ux] = color;
            }
        }
    }

    /// Alpha-blend a color onto the existing pixel at (x, y).
    #[inline]
    pub fn set_blend(&mut self, x: i32, y: i32, color: Color, alpha: u8) {
        if x >= 0 && y >= 0 {
            let (ux, uy) = (x as usize, y as usize);
            if ux < self.width && uy < self.height {
                let idx = uy * self.width + ux;
                self.pixels[idx] = color.blend(self.pixels[idx], alpha);
            }
        }
    }

    #[inline]
    pub(crate) fn get(&self, x: usize, y: usize) -> Color {
        if x < self.width && y < self.height {
            self.pixels[y * self.width + x]
        } else {
            Color::transparent()
        }
    }

    /// Draw a filled rounded rectangle.
    pub fn draw_rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, color: Color) {
        for py in 0..h {
            for px in 0..w {
                if !is_in_rounded_corner(px, py, w, h, r) {
                    self.set(x + px, y + py, color);
                }
            }
        }
    }

    /// Draw a filled rounded rectangle with alpha blending.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_rounded_rect_alpha(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        r: i32,
        color: Color,
        alpha: u8,
    ) {
        for py in 0..h {
            for px in 0..w {
                if !is_in_rounded_corner(px, py, w, h, r) {
                    self.set_blend(x + px, y + py, color, alpha);
                }
            }
        }
    }

    /// Draw a 1-bit bitmap with the given color.
    pub fn draw_bitmap(&mut self, x: i32, y: i32, data: &[u16], width: u8, color: Color) {
        for (row, &bits) in data.iter().enumerate() {
            for col in 0..width {
                if bits & (1 << (width - 1 - col)) != 0 {
                    self.set(x + col as i32, y + row as i32, color);
                }
            }
        }
    }

    /// Convert pixel pairs to half-block characters and write into a ratatui `Buffer`.
    ///
    /// Each terminal row encodes 2 pixel rows via `▀` with fg = top color, bg = bottom color.
    /// Transparent pixels use `Color::Reset`.
    pub fn render_to_buffer(&self, buf: &mut Buffer, area: Rect) {
        let term_rows = self.height.div_ceil(2);
        let cols = self.width.min(area.width as usize);
        let rows = term_rows.min(area.height as usize);

        for tr in 0..rows {
            let yt = tr * 2;
            let yb = yt + 1;
            for col in 0..cols {
                let top = self.get(col, yt);
                let bot = if yb < self.height {
                    self.get(col, yb)
                } else {
                    Color::transparent()
                };

                let t_top = top.is_transparent();
                let t_bot = bot.is_transparent();

                let cell_x = area.x + col as u16;
                let cell_y = area.y + tr as u16;

                let (ch, fg, bg) = match (t_top, t_bot) {
                    (true, true) => (' ', RColor::Reset, RColor::Reset),
                    (false, true) => ('\u{2580}', top.to_ratatui(), RColor::Reset),
                    (true, false) => ('\u{2584}', bot.to_ratatui(), RColor::Reset),
                    (false, false) => ('\u{2580}', top.to_ratatui(), bot.to_ratatui()),
                };

                if let Some(cell) = buf.cell_mut((cell_x, cell_y)) {
                    cell.set_char(ch);
                    cell.set_style(Style::default().fg(fg).bg(bg));
                }
            }
        }
    }
}

/// Check if a pixel is in the rounded corner region (outside the radius arc).
fn is_in_rounded_corner(px: i32, py: i32, w: i32, h: i32, r: i32) -> bool {
    let r2 = (r as f64) * (r as f64);
    if py < r && px < r {
        let dx = (r - 1 - px) as f64 + 0.5;
        let dy = (r - 1 - py) as f64 + 0.5;
        dx * dx + dy * dy > r2
    } else if py < r && px >= w - r {
        let dx = (px - (w - r)) as f64 + 0.5;
        let dy = (r - 1 - py) as f64 + 0.5;
        dx * dx + dy * dy > r2
    } else if py >= h - r && px < r {
        let dx = (r - 1 - px) as f64 + 0.5;
        let dy = (py - (h - r)) as f64 + 0.5;
        dx * dx + dy * dy > r2
    } else if py >= h - r && px >= w - r {
        let dx = (px - (w - r)) as f64 + 0.5;
        let dy = (py - (h - r)) as f64 + 0.5;
        dx * dx + dy * dy > r2
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    // ── Color tests ──────────────────────────────────────────────────────────

    #[test]
    fn test_color_new_is_opaque() {
        let c = Color::new(100, 150, 200);
        assert_eq!(c.r, 100);
        assert_eq!(c.g, 150);
        assert_eq!(c.b, 200);
        assert_eq!(c.a, 255);
        assert!(!c.is_transparent());
    }

    #[test]
    fn test_color_transparent() {
        let c = Color::transparent();
        assert_eq!(c.a, 0);
        assert!(c.is_transparent());
    }

    #[test]
    fn test_blend_opaque_over_transparent() {
        let fg = Color::new(200, 100, 50);
        let bg = Color::transparent();
        let result = fg.blend(bg, 255);
        assert_eq!(result.r, 200);
        assert_eq!(result.g, 100);
        assert_eq!(result.b, 50);
        assert_eq!(result.a, 255);
    }

    #[test]
    fn test_blend_zero_alpha_returns_background() {
        let fg = Color::new(200, 100, 50);
        let bg = Color::new(10, 20, 30);
        let result = fg.blend(bg, 0);
        assert_eq!(result.r, 10);
        assert_eq!(result.g, 20);
        assert_eq!(result.b, 30);
    }

    #[test]
    fn test_blend_full_alpha_returns_foreground() {
        let fg = Color::new(200, 100, 50);
        let bg = Color::new(10, 20, 30);
        let result = fg.blend(bg, 255);
        assert_eq!(result.r, 200);
        assert_eq!(result.g, 100);
        assert_eq!(result.b, 50);
    }

    #[test]
    fn test_blend_half_alpha_midpoint() {
        let fg = Color::new(200, 100, 0);
        let bg = Color::new(0, 0, 100);
        let result = fg.blend(bg, 128);
        // (200*128 + 0*127)/255 ≈ 100, (100*128 + 0*127)/255 ≈ 50, (0*128 + 100*127)/255 ≈ 49
        assert!((result.r as i16 - 100).abs() <= 2);
        assert!((result.g as i16 - 50).abs() <= 2);
        assert!((result.b as i16 - 49).abs() <= 2);
    }

    // ── PixelBuffer tests ────────────────────────────────────────────────────

    #[test]
    fn test_pixelbuffer_new_all_transparent() {
        let fb = PixelBuffer::new(4, 4);
        for y in 0..4 {
            for x in 0..4 {
                assert!(fb.get(x, y).is_transparent());
            }
        }
    }

    #[test]
    fn test_pixelbuffer_dimensions() {
        let fb = PixelBuffer::new(10, 20);
        assert_eq!(fb.width(), 10);
        assert_eq!(fb.height(), 20);
    }

    #[test]
    fn test_pixelbuffer_set_get() {
        let mut fb = PixelBuffer::new(5, 5);
        let red = Color::new(255, 0, 0);
        fb.set(2, 3, red);
        assert_eq!(fb.get(2, 3), red);
        // Other pixels remain transparent
        assert!(fb.get(0, 0).is_transparent());
    }

    #[test]
    fn test_pixelbuffer_set_out_of_bounds_no_panic() {
        let mut fb = PixelBuffer::new(5, 5);
        let c = Color::new(255, 0, 0);
        fb.set(-1, 0, c);
        fb.set(0, -1, c);
        fb.set(5, 0, c);
        fb.set(0, 5, c);
        fb.set(100, 100, c);
        // All pixels should still be transparent
        for y in 0..5 {
            for x in 0..5 {
                assert!(fb.get(x, y).is_transparent());
            }
        }
    }

    #[test]
    fn test_pixelbuffer_get_out_of_bounds_returns_transparent() {
        let fb = PixelBuffer::new(5, 5);
        assert!(fb.get(5, 0).is_transparent());
        assert!(fb.get(0, 5).is_transparent());
        assert!(fb.get(100, 100).is_transparent());
    }

    #[test]
    fn test_pixelbuffer_set_blend_composites() {
        let mut fb = PixelBuffer::new(5, 5);
        let bg = Color::new(0, 0, 100);
        fb.set(1, 1, bg);
        let fg = Color::new(200, 0, 0);
        fb.set_blend(1, 1, fg, 128);
        let result = fb.get(1, 1);
        // Should be a blend of red over blue
        assert!(result.r > 50);
        assert!(result.b > 20);
        assert!(!result.is_transparent());
    }

    // ── Rounded rect tests ───────────────────────────────────────────────────

    #[test]
    fn test_rounded_rect_fills_interior() {
        let mut fb = PixelBuffer::new(10, 10);
        let c = Color::new(100, 100, 100);
        fb.draw_rounded_rect(0, 0, 10, 10, 0, c);
        // With radius 0, all pixels should be filled
        for y in 0..10 {
            for x in 0..10 {
                assert_eq!(fb.get(x, y), c, "pixel ({x}, {y}) should be filled");
            }
        }
    }

    #[test]
    fn test_rounded_rect_corners_omitted_with_radius() {
        let mut fb = PixelBuffer::new(10, 10);
        let c = Color::new(100, 100, 100);
        fb.draw_rounded_rect(0, 0, 10, 10, 3, c);
        // Top-left corner pixel (0,0) should be omitted due to rounding
        assert!(fb.get(0, 0).is_transparent());
        // Center pixel should be filled
        assert_eq!(fb.get(5, 5), c);
    }

    #[test]
    fn test_rounded_rect_alpha_blends() {
        let mut fb = PixelBuffer::new(6, 6);
        let bg = Color::new(0, 0, 200);
        // Fill background
        for y in 0..6 {
            for x in 0..6 {
                fb.set(x, y, bg);
            }
        }
        let fg = Color::new(200, 0, 0);
        fb.draw_rounded_rect_alpha(0, 0, 6, 6, 0, fg, 128);
        let result = fb.get(3, 3);
        // Should be blended — has both red and blue components
        assert!(result.r > 50);
        assert!(result.b > 50);
    }

    // ── Bitmap drawing tests ─────────────────────────────────────────────────

    #[test]
    fn test_draw_bitmap_sets_correct_pixels() {
        let mut fb = PixelBuffer::new(10, 10);
        let c = Color::new(255, 0, 0);
        // Simple 3-wide cross pattern
        let data: [u16; 3] = [0b010, 0b111, 0b010];
        fb.draw_bitmap(1, 1, &data, 3, c);
        // Center column
        assert_eq!(fb.get(2, 1), c);
        assert_eq!(fb.get(2, 2), c);
        assert_eq!(fb.get(2, 3), c);
        // Row 2 full
        assert_eq!(fb.get(1, 2), c);
        assert_eq!(fb.get(3, 2), c);
        // Corners empty
        assert!(fb.get(1, 1).is_transparent());
        assert!(fb.get(3, 1).is_transparent());
    }

    // ── Half-block render_to_buffer tests ────────────────────────────────────

    #[test]
    fn test_render_to_buffer_both_transparent_is_space() {
        let fb = PixelBuffer::new(2, 2);
        let area = Rect::new(0, 0, 2, 1);
        let mut buf = Buffer::empty(area);
        fb.render_to_buffer(&mut buf, area);
        let cell = buf.cell((0, 0)).unwrap();
        assert_eq!(cell.symbol(), " ");
    }

    #[test]
    fn test_render_to_buffer_top_only_upper_half_block() {
        let mut fb = PixelBuffer::new(1, 2);
        fb.set(0, 0, Color::new(255, 0, 0));
        // pixel (0,1) stays transparent
        let area = Rect::new(0, 0, 1, 1);
        let mut buf = Buffer::empty(area);
        fb.render_to_buffer(&mut buf, area);
        let cell = buf.cell((0, 0)).unwrap();
        assert_eq!(cell.symbol(), "\u{2580}"); // ▀
    }

    #[test]
    fn test_render_to_buffer_bottom_only_lower_half_block() {
        let mut fb = PixelBuffer::new(1, 2);
        // pixel (0,0) stays transparent
        fb.set(0, 1, Color::new(0, 255, 0));
        let area = Rect::new(0, 0, 1, 1);
        let mut buf = Buffer::empty(area);
        fb.render_to_buffer(&mut buf, area);
        let cell = buf.cell((0, 0)).unwrap();
        assert_eq!(cell.symbol(), "\u{2584}"); // ▄
    }

    #[test]
    fn test_render_to_buffer_both_opaque_upper_half_block() {
        let mut fb = PixelBuffer::new(1, 2);
        fb.set(0, 0, Color::new(255, 0, 0));
        fb.set(0, 1, Color::new(0, 0, 255));
        let area = Rect::new(0, 0, 1, 1);
        let mut buf = Buffer::empty(area);
        fb.render_to_buffer(&mut buf, area);
        let cell = buf.cell((0, 0)).unwrap();
        assert_eq!(cell.symbol(), "\u{2580}"); // ▀
    }

    #[test]
    fn test_render_to_buffer_height_is_half_pixel_height() {
        // 4 pixel rows → 2 terminal rows
        let mut fb = PixelBuffer::new(2, 4);
        let c = Color::new(100, 100, 100);
        for y in 0..4 {
            for x in 0..2 {
                fb.set(x, y, c);
            }
        }
        let area = Rect::new(0, 0, 2, 2);
        let mut buf = Buffer::empty(area);
        fb.render_to_buffer(&mut buf, area);
        // Both terminal rows should have half-block chars
        assert_eq!(buf.cell((0, 0)).unwrap().symbol(), "\u{2580}");
        assert_eq!(buf.cell((0, 1)).unwrap().symbol(), "\u{2580}");
    }

    #[test]
    fn test_render_to_buffer_odd_pixel_height() {
        // 3 pixel rows → 2 terminal rows (ceil(3/2))
        let mut fb = PixelBuffer::new(1, 3);
        fb.set(0, 0, Color::new(255, 0, 0));
        fb.set(0, 1, Color::new(0, 255, 0));
        fb.set(0, 2, Color::new(0, 0, 255));
        let area = Rect::new(0, 0, 1, 2);
        let mut buf = Buffer::empty(area);
        fb.render_to_buffer(&mut buf, area);
        // Row 0: top=red, bot=green → ▀
        assert_eq!(buf.cell((0, 0)).unwrap().symbol(), "\u{2580}");
        // Row 1: top=blue, bot=transparent → ▀
        assert_eq!(buf.cell((0, 1)).unwrap().symbol(), "\u{2580}");
    }

    #[test]
    fn test_render_to_buffer_respects_area_bounds() {
        let mut fb = PixelBuffer::new(10, 10);
        let c = Color::new(200, 200, 200);
        for y in 0..10 {
            for x in 0..10 {
                fb.set(x, y, c);
            }
        }
        // Only render into a 3×2 area offset at (5, 5)
        let area = Rect::new(5, 5, 3, 2);
        let full_area = Rect::new(0, 0, 20, 20);
        let mut buf = Buffer::empty(full_area);
        fb.render_to_buffer(&mut buf, area);
        // Cell at (5, 5) should be a half-block
        assert_eq!(buf.cell((5, 5)).unwrap().symbol(), "\u{2580}");
        // Cell at (4, 5) should be untouched (space)
        assert_eq!(buf.cell((4, 5)).unwrap().symbol(), " ");
    }
}
