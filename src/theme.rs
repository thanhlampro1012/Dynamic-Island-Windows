//! Bảng màu và cỡ chữ dùng chung. Mọi màn hình lấy màu từ đây, không viết cứng.

use crate::config::AppConfig;
use crate::renderer::Rgba;

/// Bốn cỡ chữ của toàn app (DIP, trước khi nhân `fontScale`).
pub const TEXT: f32 = 13.5;
pub const SMALL: f32 = 12.0;
pub const META: f32 = 11.0;
pub const BADGE: f32 = 9.0;

pub const REGULAR: u16 = 400;
pub const STRONG: u16 = 600;

/// Màu nhấn có sẵn trong Cài đặt.
pub const ACCENTS: [&str; 6] = [
    "#81CFFF", "#A5B4FC", "#F0A6CA", "#F5B971", "#8BD9A8", "#C3CDDA",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// Chế độ tương phản cao của Windows: nền đặc, không phủ màu app.
    pub contrast: bool,
    /// Windows tắt "Transparency effects": không có gì để nhìn xuyên, nên tô nền đặc.
    pub solid: bool,
    // Nền
    pub surface: Rgba,
    pub field: Rgba,
    pub raised: Rgba,
    // Chữ
    pub text: Rgba,
    pub muted: Rgba,
    pub faint: Rgba,
    // Nét và ý nghĩa
    pub border: Rgba,
    pub accent: Rgba,
    pub error: Rgba,
    pub warning: Rgba,
    pub success: Rgba,
    pub badge: Rgba,
}

const DARK: Theme = Theme {
    dark: true,
    contrast: false,
    solid: false,
    surface: Rgba::u8(9, 13, 22, 1.0),
    field: Rgba::u8(4, 7, 13, 1.0),
    raised: Rgba::u8(34, 43, 60, 1.0),
    text: Rgba::u8(244, 247, 251, 1.0),
    muted: Rgba::u8(181, 197, 217, 1.0),
    faint: Rgba::u8(150, 168, 191, 1.0),
    border: Rgba::u8(82, 96, 118, 1.0),
    accent: Rgba::u8(129, 207, 255, 1.0),
    error: Rgba::u8(255, 165, 165, 1.0),
    warning: Rgba::u8(240, 212, 140, 1.0),
    success: Rgba::u8(122, 214, 158, 1.0),
    badge: Rgba::u8(214, 48, 54, 1.0),
};

const LIGHT: Theme = Theme {
    dark: false,
    contrast: false,
    solid: false,
    surface: Rgba::u8(246, 249, 253, 1.0),
    field: Rgba::u8(255, 255, 255, 1.0),
    raised: Rgba::u8(222, 230, 241, 1.0),
    text: Rgba::u8(18, 26, 40, 1.0),
    muted: Rgba::u8(66, 80, 101, 1.0),
    faint: Rgba::u8(86, 100, 122, 1.0),
    border: Rgba::u8(150, 165, 186, 1.0),
    accent: Rgba::u8(0, 92, 158, 1.0),
    error: Rgba::u8(176, 28, 36, 1.0),
    warning: Rgba::u8(122, 78, 0, 1.0),
    success: Rgba::u8(18, 104, 56, 1.0),
    badge: Rgba::u8(200, 34, 42, 1.0),
};

/// Khay icon nằm trên Taskbar của Windows nên luôn dùng bộ tối.
pub const DOCK: Theme = DARK;

impl Theme {
    pub fn resolve(cfg: &AppConfig) -> Self {
        if let Some(hc) = crate::system::high_contrast_colors() {
            return Self::high_contrast(hc);
        }
        let dark = match cfg.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => !crate::system::apps_use_light_theme(),
        };
        Self {
            solid: !crate::system::transparency_effects(),
            ..Self::build(dark, &cfg.accent_color)
        }
    }

    pub fn build(dark: bool, accent_hex: &str) -> Self {
        let mut t = if dark { DARK } else { LIGHT };
        t.accent = readable(Rgba::from_hex(accent_hex, 1.0), t.surface, 5.0);
        t
    }

    /// Dùng đúng bộ màu người dùng chọn trong Windows.
    fn high_contrast(c: crate::system::HighContrastColors) -> Self {
        Self {
            dark: luminance(c.window) < 0.5,
            contrast: true,
            solid: true,
            surface: c.window,
            field: c.window,
            raised: c.window,
            text: c.text,
            muted: c.text,
            faint: c.text,
            border: c.text,
            accent: c.link,
            error: c.text,
            warning: c.text,
            success: c.text,
            badge: c.link,
        }
    }

    /// Lớp phủ nhẹ khi rê chuột vào một dòng.
    pub fn hover(&self) -> Rgba {
        self.text
            .with_alpha(if self.contrast { 0.20 } else { 0.075 })
    }

    /// Khối kính nổi nhẹ gom các tin của cùng một app.
    pub fn card(&self) -> Rgba {
        self.text.with_alpha(if self.contrast { 0.0 } else { 0.05 })
    }

    pub fn divider(&self) -> Rgba {
        self.text.with_alpha(0.09)
    }

    /// Dòng đang chọn bằng bàn phím.
    pub fn selected(&self) -> Rgba {
        mix(self.surface, self.accent, 0.20)
    }

    /// Màu chữ theo màu app, luôn đủ rõ trên nền popup.
    pub fn tinted_text(&self, color: Rgba) -> Rgba {
        readable(color, self.surface, 4.5)
    }
}

pub fn luminance(c: Rgba) -> f32 {
    let f = |v: f32| {
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
}

pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let m = |x: f32, y: f32| x + (y - x) * t;
    Rgba::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), m(a.a, b.a))
}

/// Chữ trắng hay xanh đen trên nút, chọn bên có tương phản cao hơn.
pub fn on_color(bg: Rgba) -> Rgba {
    let light = Rgba::u8(255, 255, 255, 1.0);
    let dark = Rgba::u8(10, 16, 28, 1.0);
    if contrast(light, bg) >= contrast(dark, bg) {
        light
    } else {
        dark
    }
}

/// Pha dần về trắng hoặc đen cho tới khi đủ tương phản, giữ lại sắc gốc nhiều nhất có thể.
fn readable(color: Rgba, bg: Rgba, min: f32) -> Rgba {
    let end = if luminance(bg) < 0.4 {
        Rgba::new(1.0, 1.0, 1.0, color.a)
    } else {
        Rgba::new(0.0, 0.0, 0.0, color.a)
    };
    (0..=20)
        .map(|i| mix(color, end, i as f32 / 20.0))
        .find(|c| contrast(*c, bg) >= min)
        .unwrap_or(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_colour_is_readable_in_both_themes() {
        for dark in [true, false] {
            for accent in ACCENTS {
                let t = Theme::build(dark, accent);
                for (name, c, min) in [
                    ("text", t.text, 7.0),
                    ("muted", t.muted, 5.0),
                    ("faint", t.faint, 4.5),
                    ("accent", t.accent, 4.5),
                    ("error", t.error, 4.5),
                    ("warning", t.warning, 4.5),
                    ("success", t.success, 4.5),
                ] {
                    for bg in [t.surface, t.field] {
                        let r = contrast(c, bg);
                        assert!(r >= min, "{name} dark={dark} {accent}: {r:.1}");
                    }
                }
                assert!(contrast(t.text, t.raised) >= 7.0);
                assert!(contrast(t.text, t.selected()) >= 7.0);
                assert!(contrast(t.muted, t.selected()) >= 4.5);
                assert!(contrast(on_color(t.badge), t.badge) >= 4.5);
            }
        }
    }

    #[test]
    fn button_label_is_readable_on_every_brand_colour() {
        for hex in [
            "#81CFFF", "#0068FF", "#D97757", "#10A37F", "#25D366", "#5865F2", "#EA4335", "#FF0000",
            "#6E7681", "#E2E8F0",
        ] {
            let bg = Rgba::from_hex(hex, 1.0);
            let r = contrast(on_color(bg), bg);
            assert!(r >= 4.5, "{hex}: {r:.1}");
        }
    }
}
