use splash2d_core::gfx::{
    color::Color,
    gradient::{ColorGradient, LinearGradient},
};

/// Default Splash Charts palette (matching `@splash2d/charts` config.ts).
pub const DEFAULT_PALETTE: &[&str] = &[
    "#38bdf8", "#818cf8", "#34d399", "#fbbf24", "#f472b6", "#fb923c", "#a78bfa", "#2dd4bf",
    "#f87171", "#60a5fa",
];

pub const DEFAULT_BAR_FILL: &str = "#38bdf8";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeContrast {
    pub is_light_surface: bool,
    pub card_bg: [f32; 4],
    pub title: [f32; 4],
    pub subtitle: [f32; 4],
    pub axis: [f32; 4],
    pub grid: [f32; 4],
    pub axis_text: [f32; 4],
    pub legend_text: [f32; 4],
    pub tooltip_bg: [f32; 4],
    pub tooltip_border: [f32; 4],
    pub tooltip_text: [f32; 4],
}

/// Parses a CSS hex color string (`#RGB`, `#RRGGBB`, `#RRGGBBAA`, or `"transparent"`)
/// into linear `[r, g, b, a]` floats in `0.0..=1.0`.
pub fn parse_hex_rgba(input: &str) -> [f32; 4] {
    let trimmed = input.trim();
    if trimmed.eq_ignore_ascii_case("transparent") || trimmed.eq_ignore_ascii_case("none") {
        return [0.0, 0.0, 0.0, 0.0];
    }
    Color::hex_to_float_array(trimmed)
}

/// Computes relative luminance (WCAG) for `[r, g, b, a]`.
#[inline]
pub fn relative_luminance(rgba: [f32; 4]) -> f32 {
    0.2126 * rgba[0] + 0.7152 * rgba[1] + 0.0722 * rgba[2]
}

/// Picks a high-contrast border color for a filled mark (DRY across all renderers).
#[inline]
pub fn contrast_border(fill: [f32; 4]) -> [f32; 4] {
    if relative_luminance(fill) > 0.55 {
        [
            (fill[0] * 0.55).clamp(0.0, 1.0),
            (fill[1] * 0.55).clamp(0.0, 1.0),
            (fill[2] * 0.55).clamp(0.0, 1.0),
            fill[3],
        ]
    } else {
        [
            (fill[0] + (1.0 - fill[0]) * 0.45).clamp(0.0, 1.0),
            (fill[1] + (1.0 - fill[1]) * 0.45).clamp(0.0, 1.0),
            (fill[2] + (1.0 - fill[2]) * 0.45).clamp(0.0, 1.0),
            fill[3],
        ]
    }
}

/// Default top-down linear gradient used for the chart card background.
pub fn default_card_background_gradient() -> ColorGradient {
    ColorGradient::Linear(
        LinearGradient::new([0.0, 0.0], [0.0, 1.0])
            .add_stop(0.0, Color::new_hex("#24344ff5"))
            .add_stop(0.5, Color::new_hex("#111c33f5"))
            .add_stop(1.0, Color::new_hex("#050914fa")),
    )
}

/// Derives a top-down linear background gradient from a base card RGBA color and surface polarity.
/// Returns `None` for fully transparent backgrounds (`alpha <= 0.001`).
pub fn derive_card_background_gradient(
    base_rgba: [f32; 4],
    is_light_surface: bool,
) -> Option<ColorGradient> {
    let alpha = base_rgba[3].clamp(0.0, 1.0);
    if alpha <= 0.001 {
        return None;
    }

    let lerp_rgb = |a: [f32; 3], b: [f32; 3], t: f32| -> Color {
        Color::from_float(
            (a[0] + (b[0] - a[0]) * t).clamp(0.0, 1.0),
            (a[1] + (b[1] - a[1]) * t).clamp(0.0, 1.0),
            (a[2] + (b[2] - a[2]) * t).clamp(0.0, 1.0),
            alpha,
        )
    };
    let base_rgb = [base_rgba[0], base_rgba[1], base_rgba[2]];

    let (top_col, mid_col, bot_col) = if is_light_surface {
        let top = lerp_rgb(base_rgb, [1.0, 1.0, 1.0], 0.55);
        let mid = Color::from_float(base_rgb[0], base_rgb[1], base_rgb[2], alpha);
        let bot = lerp_rgb(base_rgb, [0.76, 0.83, 0.92], 0.35);
        (top, mid, bot)
    } else {
        let top = lerp_rgb(base_rgb, [0.24, 0.34, 0.52], 0.42);
        let mid = Color::from_float(base_rgb[0], base_rgb[1], base_rgb[2], alpha);
        let bot = lerp_rgb(base_rgb, [0.02, 0.04, 0.09], 0.55);
        (top, mid, bot)
    };

    Some(ColorGradient::Linear(
        LinearGradient::new([0.0, 0.0], [0.0, 1.0])
            .add_stop(0.0, top_col)
            .add_stop(0.5, mid_col)
            .add_stop(1.0, bot_col),
    ))
}

/// Resolves dark/light surface contrast colors from an optional background color override.
pub fn resolve_theme_contrast(background_color: Option<&str>) -> ThemeContrast {
    resolve_theme_contrast_with_gradient(background_color, None)
}

/// Resolves dark/light surface contrast colors from optional background color / Splash gradient.
pub fn resolve_theme_contrast_with_gradient(
    background_color: Option<&str>,
    background_gradient: Option<&ColorGradient>,
) -> ThemeContrast {
    let card_bg = background_color
        .map(parse_hex_rgba)
        .unwrap_or_else(|| parse_hex_rgba("#0f172ae6"));
    let is_light_surface = if let Some(grad) = background_gradient {
        let samples = grad.generate_lut(5);
        let avg_lum: f32 = samples
            .iter()
            .map(|c| {
                let (r, g, b, a) = c.to_float();
                relative_luminance([r, g, b, a])
            })
            .sum::<f32>()
            / samples.len().max(1) as f32;
        avg_lum > 0.55
    } else {
        background_color.is_some() && relative_luminance(card_bg) > 0.55
    };

    if is_light_surface {
        ThemeContrast {
            is_light_surface: true,
            card_bg,
            title: parse_hex_rgba("#0f172a"),
            subtitle: parse_hex_rgba("#475569"),
            axis: parse_hex_rgba("#64748b"),
            grid: parse_hex_rgba("#cbd5e166"),
            axis_text: parse_hex_rgba("#334155"),
            legend_text: parse_hex_rgba("#1e293b"),
            tooltip_bg: parse_hex_rgba("#0f172af2"),
            tooltip_border: parse_hex_rgba("#334155"),
            tooltip_text: parse_hex_rgba("#f8fafc"),
        }
    } else {
        ThemeContrast {
            is_light_surface: false,
            card_bg,
            title: parse_hex_rgba("#f8fafc"),
            subtitle: parse_hex_rgba("#94a3b8"),
            axis: parse_hex_rgba("#64748b"),
            grid: parse_hex_rgba("#33415555"),
            axis_text: parse_hex_rgba("#cbd5e1"),
            legend_text: parse_hex_rgba("#e2e8f0"),
            tooltip_bg: parse_hex_rgba("#0f172af2"),
            tooltip_border: parse_hex_rgba("#475569"),
            tooltip_text: parse_hex_rgba("#f8fafc"),
        }
    }
}

/// Resolves palette color by dataset index.
#[inline]
pub fn palette_color(index: usize) -> [f32; 4] {
    parse_hex_rgba(DEFAULT_PALETTE[index % DEFAULT_PALETTE.len()])
}

/// Formats numeric tick/label values compactly without JS `toLocaleString` overhead.
pub fn format_compact_number(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let abs = value.abs();
    if abs >= 1_000_000_000.0 {
        return format!("{:.1}B", value / 1_000_000_000.0);
    }
    if abs >= 1_000_000.0 {
        return format!("{:.1}M", value / 1_000_000.0);
    }
    if abs >= 10_000.0 {
        return format!("{:.1}K", value / 1_000.0);
    }
    if (value - value.round()).abs() < 1e-6 {
        format!("{}", value.round() as i64)
    } else {
        let s = format!("{:.2}", value);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
