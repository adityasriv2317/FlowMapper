use windows_reactor::*;

/// Shared embedded icon bytes so TitleBar and headers never depend on external files.
pub const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

pub fn app_icon() -> Icon {
    Icon::image_data(EncodedImage::from_static(APP_ICON_PNG))
}

#[derive(Clone, Copy)]
pub struct UiColors {
    pub is_dark: bool,
    pub accent: Color,
    pub accent_soft: Color,
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub muted_text: Color,
    pub subtle_bg: Color,
    pub border: Color,
    pub pad_body: Color,
    pub pad_well: Color,
    pub pad_btn: Color,
    pub face_a: Color,
    pub face_b: Color,
    pub face_x: Color,
    pub face_y: Color,
}

impl UiColors {
    pub fn for_scheme(is_dark: bool) -> Self {
        if is_dark {
            Self {
                is_dark: true,
                accent: Color::rgb(76, 194, 255),
                accent_soft: Color::argb(46, 76, 194, 255),
                success: Color::rgb(108, 203, 95),
                success_soft: Color::argb(40, 108, 203, 95),
                warning: Color::rgb(252, 225, 0),
                warning_soft: Color::argb(38, 252, 225, 0),
                muted_text: Color::argb(175, 255, 255, 255),
                subtle_bg: Color::argb(18, 255, 255, 255),
                border: Color::argb(40, 255, 255, 255),
                pad_body: Color::rgb(42, 46, 56),
                pad_well: Color::rgb(24, 27, 34),
                pad_btn: Color::rgb(58, 63, 76),
                face_a: Color::rgb(46, 174, 88),
                face_b: Color::rgb(218, 66, 62),
                face_x: Color::rgb(45, 134, 224),
                face_y: Color::rgb(214, 168, 24),
            }
        } else {
            Self {
                is_dark: false,
                accent: Color::rgb(0, 103, 192),
                accent_soft: Color::argb(30, 0, 103, 192),
                success: Color::rgb(15, 123, 15),
                success_soft: Color::argb(26, 15, 123, 15),
                warning: Color::rgb(157, 93, 0),
                warning_soft: Color::argb(26, 217, 119, 6),
                muted_text: Color::argb(165, 0, 0, 0),
                subtle_bg: Color::argb(12, 0, 0, 0),
                border: Color::argb(28, 0, 0, 0),
                pad_body: Color::rgb(232, 236, 244),
                pad_well: Color::rgb(208, 214, 226),
                pad_btn: Color::rgb(248, 250, 253),
                face_a: Color::rgb(31, 138, 61),
                face_b: Color::rgb(199, 50, 40),
                face_x: Color::rgb(29, 111, 194),
                face_y: Color::rgb(199, 154, 0),
            }
        }
    }

    pub fn text_on_fill(&self) -> Color {
        if self.is_dark {
            Color::rgb(12, 18, 26)
        } else {
            Color::rgb(255, 255, 255)
        }
    }
}

pub fn card(content: impl Into<View>) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(8.0)
        .padding(14.0)
        .content(content)
}

pub fn card_compact(content: impl Into<View>) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(8.0)
        .padding(Thickness::xy(14.0, 10.0))
        .content(content)
}

pub fn section_header(title: impl AsRef<str>, subtitle: impl AsRef<str>, c: UiColors) -> StackPanel {
    let sub = subtitle.as_ref();
    let mut panel = StackPanel::new().spacing(2.0);
    let heading = TextBlock::new()
        .text(title)
        .font_size(14.0)
        .font_weight(FontWeight::SEMI_BOLD);
    if sub.is_empty() {
        panel = panel.children((heading,));
    } else {
        panel = panel.children((
            heading,
            TextBlock::new()
                .text(sub)
                .font_size(12.0)
                .foreground(c.muted_text)
                .text_wrapping(TextWrapping::Wrap),
        ));
    }
    panel
}

pub fn pill(label: impl AsRef<str>, bg: Color, fg: Color, border: Color) -> Border {
    Border::new()
        .background(bg)
        .border_brush(border)
        .border_thickness(1.0)
        .corner_radius(12.0)
        .padding(Thickness::xy(10.0, 4.0))
        .vertical_alignment(VerticalAlignment::Center)
        .content(
            TextBlock::new()
                .text(label)
                .font_size(11.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .foreground(fg),
        )
}

pub fn keycap(label: impl AsRef<str>, active: bool, c: UiColors) -> Border {
    Border::new()
        .background(if active { c.accent } else { c.subtle_bg })
        .border_brush(if active { c.accent } else { c.border })
        .border_thickness(1.0)
        .corner_radius(5.0)
        .padding(Thickness::xy(8.0, 3.0))
        .vertical_alignment(VerticalAlignment::Center)
        .content(
            TextBlock::new()
                .text(label)
                .font_size(11.0)
                .font_weight(FontWeight::BOLD)
                .foreground(if active {
                    c.text_on_fill()
                } else {
                    c.muted_text
                }),
        )
}
