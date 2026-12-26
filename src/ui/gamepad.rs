use windows_reactor::*;

use crate::controller::{ControlId, ControllerState};
use crate::ui::palette::UiColors;

/// Builds a scalable native WinUI 3 live gamepad visualization inside a `Viewbox`.
/// Every button, trigger, D-Pad direction, and analog stick updates in real time.
/// Clicking any control invokes `on_control(ControlId)` to open its binding editor.
pub fn build_live_gamepad<F>(
    live: &ControllerState,
    selected: Option<ControlId>,
    trigger_threshold: f32,
    c: UiColors,
    target_height: f64,
    on_control: F,
) -> View
where
    F: Fn(ControlId) -> Callback<()> + Clone,
{
    let w = 480.0;
    let h = 300.0;
    let mut children: Vec<View> = Vec::new();

    // Analog triggers (LT / RT)
    children.push(trigger_bar(
        82.0,
        10.0,
        88.0,
        24.0,
        "LT",
        live.left_trigger,
        trigger_threshold,
        live.is_pressed(ControlId::LT),
        selected == Some(ControlId::LT),
        false,
        c,
        on_control(ControlId::LT),
    ));
    children.push(trigger_bar(
        310.0,
        10.0,
        88.0,
        24.0,
        "RT",
        live.right_trigger,
        trigger_threshold,
        live.is_pressed(ControlId::RT),
        selected == Some(ControlId::RT),
        true,
        c,
        on_control(ControlId::RT),
    ));

    // Bumpers (LB / RB)
    children.push(pad_button(
        74.0,
        40.0,
        104.0,
        24.0,
        "LB",
        live.is_pressed(ControlId::LB),
        selected == Some(ControlId::LB),
        6.0,
        c.accent,
        c,
        on_control(ControlId::LB),
    ));
    children.push(pad_button(
        302.0,
        40.0,
        104.0,
        24.0,
        "RB",
        live.is_pressed(ControlId::RB),
        selected == Some(ControlId::RB),
        6.0,
        c.accent,
        c,
        on_control(ControlId::RB),
    ));

    // Sculpted native controller shell (left grip, right grip, central bridge)
    children.push(
        Rectangle::new()
            .width(126.0)
            .height(216.0)
            .radius_x(54.0)
            .radius_y(54.0)
            .fill(c.pad_body)
            .stroke(c.border)
            .stroke_thickness(1.5)
            .canvas_left(44.0)
            .canvas_top(68.0)
            .into(),
    );
    children.push(
        Rectangle::new()
            .width(126.0)
            .height(216.0)
            .radius_x(54.0)
            .radius_y(54.0)
            .fill(c.pad_body)
            .stroke(c.border)
            .stroke_thickness(1.5)
            .canvas_left(310.0)
            .canvas_top(68.0)
            .into(),
    );
    children.push(
        Rectangle::new()
            .width(340.0)
            .height(148.0)
            .radius_x(48.0)
            .radius_y(48.0)
            .fill(c.pad_body)
            .stroke(c.border)
            .stroke_thickness(1.5)
            .canvas_left(70.0)
            .canvas_top(68.0)
            .into(),
    );
    // Clean interior cover so shell looks unified
    children.push(
        Rectangle::new()
            .width(336.0)
            .height(142.0)
            .radius_x(46.0)
            .radius_y(46.0)
            .fill(c.pad_body)
            .canvas_left(72.0)
            .canvas_top(71.0)
            .into(),
    );

    // Center Guide badge (visual emblem)
    children.push(
        Border::new()
            .width(38.0)
            .height(38.0)
            .corner_radius(19.0)
            .background(if live.connected { c.accent_soft } else { c.pad_well })
            .border_brush(if live.connected { c.accent } else { c.border })
            .border_thickness(1.5)
            .canvas_left(221.0)
            .canvas_top(82.0)
            .content(
                TextBlock::new()
                    .text("FM")
                    .font_size(11.0)
                    .font_weight(FontWeight::BOLD)
                    .foreground(if live.connected { c.accent } else { c.muted_text })
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center),
            )
            .into(),
    );

    // Back / Start buttons
    children.push(pad_button(
        166.0,
        126.0,
        36.0,
        22.0,
        "Back",
        live.is_pressed(ControlId::Back),
        selected == Some(ControlId::Back),
        11.0,
        c.accent,
        c,
        on_control(ControlId::Back),
    ));
    children.push(pad_button(
        278.0,
        126.0,
        36.0,
        22.0,
        "Start",
        live.is_pressed(ControlId::Start),
        selected == Some(ControlId::Start),
        11.0,
        c.accent,
        c,
        on_control(ControlId::Start),
    ));

    // Left Stick well + live displaced cap
    children.push(stick_pad_control(
        88.0,
        106.0,
        74.0,
        "L3",
        live.left_stick.x,
        live.left_stick.y,
        live.is_pressed(ControlId::LeftStickClick),
        selected == Some(ControlId::LeftStickClick),
        c,
        on_control(ControlId::LeftStickClick),
    ));

    // D-Pad
    children.push(pad_button(
        169.0,
        154.0,
        28.0,
        28.0,
        "▲",
        live.is_pressed(ControlId::DPadUp),
        selected == Some(ControlId::DPadUp),
        5.0,
        c.accent,
        c,
        on_control(ControlId::DPadUp),
    ));
    children.push(pad_button(
        169.0,
        200.0,
        28.0,
        28.0,
        "▼",
        live.is_pressed(ControlId::DPadDown),
        selected == Some(ControlId::DPadDown),
        5.0,
        c.accent,
        c,
        on_control(ControlId::DPadDown),
    ));
    children.push(pad_button(
        145.0,
        177.0,
        28.0,
        28.0,
        "◄",
        live.is_pressed(ControlId::DPadLeft),
        selected == Some(ControlId::DPadLeft),
        5.0,
        c.accent,
        c,
        on_control(ControlId::DPadLeft),
    ));
    children.push(pad_button(
        193.0,
        177.0,
        28.0,
        28.0,
        "►",
        live.is_pressed(ControlId::DPadRight),
        selected == Some(ControlId::DPadRight),
        5.0,
        c.accent,
        c,
        on_control(ControlId::DPadRight),
    ));

    // Right Stick well + live displaced cap
    children.push(stick_pad_control(
        258.0,
        156.0,
        70.0,
        "R3",
        live.right_stick.x,
        live.right_stick.y,
        live.is_pressed(ControlId::RightStickClick),
        selected == Some(ControlId::RightStickClick),
        c,
        on_control(ControlId::RightStickClick),
    ));

    // Face buttons (A, B, X, Y)
    children.push(pad_button(
        352.0,
        92.0,
        32.0,
        32.0,
        "Y",
        live.is_pressed(ControlId::FaceY),
        selected == Some(ControlId::FaceY),
        16.0,
        c.face_y,
        c,
        on_control(ControlId::FaceY),
    ));
    children.push(pad_button(
        322.0,
        122.0,
        32.0,
        32.0,
        "X",
        live.is_pressed(ControlId::FaceX),
        selected == Some(ControlId::FaceX),
        16.0,
        c.face_x,
        c,
        on_control(ControlId::FaceX),
    ));
    children.push(pad_button(
        382.0,
        122.0,
        32.0,
        32.0,
        "B",
        live.is_pressed(ControlId::FaceB),
        selected == Some(ControlId::FaceB),
        16.0,
        c.face_b,
        c,
        on_control(ControlId::FaceB),
    ));
    children.push(pad_button(
        352.0,
        152.0,
        32.0,
        32.0,
        "A",
        live.is_pressed(ControlId::FaceA),
        selected == Some(ControlId::FaceA),
        16.0,
        c.face_a,
        c,
        on_control(ControlId::FaceA),
    ));

    // Connection caption badge beneath bridge
    children.push(
        TextBlock::new()
            .text(if live.connected {
                format!("● {}", live.device_name)
            } else {
                "○ Waiting for XInput controller...".to_string()
            })
            .font_size(10.5)
            .foreground(if live.connected { c.success } else { c.muted_text })
            .canvas_left(174.0)
            .canvas_top(238.0)
            .into(),
    );

    Viewbox::new()
        .height(target_height)
        .horizontal_alignment(HorizontalAlignment::Center)
        .content(
            Canvas::new()
                .width(w)
                .height(h)
                .opacity(if live.connected { 1.0 } else { 0.78 })
                .children(children),
        )
        .into()
}

#[allow(clippy::too_many_arguments)]
fn pad_button(
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    label: &str,
    pressed: bool,
    selected: bool,
    radius: f64,
    active_color: Color,
    c: UiColors,
    on_click: Callback<()>,
) -> View {
    let bg = if pressed { active_color } else { c.pad_btn };
    let border = if selected {
        c.accent
    } else if pressed {
        Color::argb(220, 255, 255, 255)
    } else {
        c.border
    };
    let fg = if pressed {
        Color::rgb(255, 255, 255)
    } else if c.is_dark {
        Color::rgb(240, 244, 250)
    } else {
        Color::rgb(28, 32, 42)
    };
    let font_size = if label.len() > 2 { 9.0 } else { 11.0 };

    Border::new()
        .width(width)
        .height(height)
        .background(bg)
        .border_brush(border)
        .border_thickness(if selected { 2.5 } else { 1.5 })
        .corner_radius(radius)
        .canvas_left(left)
        .canvas_top(top)
        .content(
            Button::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .padding(0.0)
                .background(Color::transparent())
                .on_click(on_click)
                .content(
                    TextBlock::new()
                        .text(label)
                        .font_size(font_size)
                        .font_weight(if pressed { FontWeight::BOLD } else { FontWeight::SEMI_BOLD })
                        .foreground(fg)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center),
                ),
        )
        .into()
}

#[allow(clippy::too_many_arguments)]
fn trigger_bar(
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    label: &str,
    value: f32,
    threshold: f32,
    pressed: bool,
    selected: bool,
    from_right: bool,
    c: UiColors,
    on_click: Callback<()>,
) -> View {
    let clamped = value.clamp(0.0, 1.0) as f64;
    let fill_w = (width - 4.0) * clamped;
    let thresh_x = if from_right {
        (width - 4.0) * (1.0 - threshold.clamp(0.05, 0.95) as f64)
    } else {
        (width - 4.0) * (threshold.clamp(0.05, 0.95) as f64)
    };
    let fill_x = if from_right {
        (width - 2.0) - fill_w
    } else {
        2.0
    };

    let stage = Canvas::new()
        .width(width - 4.0)
        .height(height - 4.0)
        .children((
            Rectangle::new()
                .width(fill_w)
                .height(height - 4.0)
                .radius_x(4.0)
                .radius_y(4.0)
                .fill(if pressed { c.accent } else { c.accent_soft })
                .canvas_left(fill_x - 2.0)
                .canvas_top(0.0),
            Rectangle::new()
                .width(2.0)
                .height(height - 4.0)
                .fill(c.warning)
                .canvas_left(thresh_x)
                .canvas_top(0.0),
            TextBlock::new()
                .text(format!("{label}  {:.0}%", value * 100.0))
                .font_size(10.0)
                .font_weight(FontWeight::BOLD)
                .foreground(if pressed {
                    c.text_on_fill()
                } else if c.is_dark {
                    Color::rgb(240, 244, 250)
                } else {
                    Color::rgb(28, 32, 42)
                })
                .canvas_left(18.0)
                .canvas_top(2.5),
        ));

    Border::new()
        .width(width)
        .height(height)
        .background(c.pad_well)
        .border_brush(if selected { c.accent } else { c.border })
        .border_thickness(if selected { 2.5 } else { 1.5 })
        .corner_radius(6.0)
        .canvas_left(left)
        .canvas_top(top)
        .content(
            Button::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .padding(0.0)
                .background(Color::transparent())
                .on_click(on_click)
                .content(stage),
        )
        .into()
}

#[allow(clippy::too_many_arguments)]
fn stick_pad_control(
    left: f64,
    top: f64,
    size: f64,
    label: &str,
    sx: f32,
    sy: f32,
    pressed: bool,
    selected: bool,
    c: UiColors,
    on_click: Callback<()>,
) -> View {
    let cap_size = size * 0.56;
    let travel = (size - cap_size) * 0.45;
    let cx = (size - cap_size) / 2.0 + (sx.clamp(-1.0, 1.0) as f64) * travel;
    let cy = (size - cap_size) / 2.0 - (sy.clamp(-1.0, 1.0) as f64) * travel;

    let canvas = Canvas::new()
        .width(size)
        .height(size)
        .children((
            // Crosshair
            Rectangle::new()
                .width(1.0)
                .height(size - 16.0)
                .fill(c.border)
                .canvas_left(size / 2.0 - 0.5)
                .canvas_top(8.0),
            Rectangle::new()
                .width(size - 16.0)
                .height(1.0)
                .fill(c.border)
                .canvas_left(8.0)
                .canvas_top(size / 2.0 - 0.5),
            // Displaced cap
            Border::new()
                .width(cap_size)
                .height(cap_size)
                .corner_radius(cap_size / 2.0)
                .background(if pressed { c.accent } else { c.pad_btn })
                .border_brush(if pressed { Color::rgb(255, 255, 255) } else { c.border })
                .border_thickness(if pressed { 2.0 } else { 1.5 })
                .canvas_left(cx)
                .canvas_top(cy)
                .content(
                    TextBlock::new()
                        .text(label)
                        .font_size(10.0)
                        .font_weight(FontWeight::BOLD)
                        .foreground(if pressed {
                            c.text_on_fill()
                        } else if c.is_dark {
                            Color::rgb(240, 244, 250)
                        } else {
                            Color::rgb(28, 32, 42)
                        })
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center),
                ),
        ));

    Border::new()
        .width(size)
        .height(size)
        .background(c.pad_well)
        .border_brush(if selected { c.accent } else { c.border })
        .border_thickness(if selected { 2.5 } else { 1.5 })
        .corner_radius(size / 2.0)
        .canvas_left(left)
        .canvas_top(top)
        .content(
            Button::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .padding(0.0)
                .background(Color::transparent())
                .on_click(on_click)
                .content(canvas),
        )
        .into()
}

/// Dual stick dead-zone visualizer built with native WinUI 3 `Canvas` & `Ellipse`.
pub fn build_stick_visualizer(
    title: &str,
    mode_label: &str,
    raw_x: f32,
    raw_y: f32,
    filt_x: f32,
    filt_y: f32,
    inner_dz: f32,
    outer_dz: f32,
    c: UiColors,
) -> View {
    let stage = 164.0;
    let r_max = 76.0;
    let outer_d = r_max * 2.0 * (outer_dz.clamp(0.5, 1.0) as f64);
    let inner_d = r_max * 2.0 * (inner_dz.clamp(0.0, 0.85) as f64);

    let raw_px = stage / 2.0 - 6.0 + (raw_x.clamp(-1.0, 1.0) as f64) * r_max;
    let raw_py = stage / 2.0 - 6.0 - (raw_y.clamp(-1.0, 1.0) as f64) * r_max;
    let filt_px = stage / 2.0 - 5.0 + (filt_x.clamp(-1.0, 1.0) as f64) * r_max;
    let filt_py = stage / 2.0 - 5.0 - (filt_y.clamp(-1.0, 1.0) as f64) * r_max;

    let canvas = Canvas::new()
        .width(stage)
        .height(stage)
        .horizontal_alignment(HorizontalAlignment::Center)
        .children((
            // Outer base circle
            Ellipse::new()
                .width(stage - 4.0)
                .height(stage - 4.0)
                .fill(c.pad_well)
                .stroke(c.border)
                .stroke_thickness(1.5)
                .canvas_left(2.0)
                .canvas_top(2.0),
            // Outer dead zone ring
            Ellipse::new()
                .width(outer_d)
                .height(outer_d)
                .stroke(c.accent)
                .stroke_thickness(1.0)
                .opacity(0.6)
                .canvas_left((stage - outer_d) / 2.0)
                .canvas_top((stage - outer_d) / 2.0),
            // Inner dead zone ring
            Ellipse::new()
                .width(inner_d)
                .height(inner_d)
                .fill(c.warning_soft)
                .stroke(c.warning)
                .stroke_thickness(1.0)
                .canvas_left((stage - inner_d) / 2.0)
                .canvas_top((stage - inner_d) / 2.0),
            // Crosshair
            Rectangle::new()
                .width(1.0)
                .height(stage - 14.0)
                .fill(c.border)
                .canvas_left(stage / 2.0 - 0.5)
                .canvas_top(7.0),
            Rectangle::new()
                .width(stage - 14.0)
                .height(1.0)
                .fill(c.border)
                .canvas_left(7.0)
                .canvas_top(stage / 2.0 - 0.5),
            // Raw input ring
            Ellipse::new()
                .width(12.0)
                .height(12.0)
                .stroke(if c.is_dark { Color::rgb(225, 230, 240) } else { Color::rgb(40, 46, 56) })
                .stroke_thickness(2.0)
                .canvas_left(raw_px)
                .canvas_top(raw_py),
            // Filtered output dot
            Ellipse::new()
                .width(10.0)
                .height(10.0)
                .fill(c.accent)
                .stroke(Color::rgb(255, 255, 255))
                .stroke_thickness(1.0)
                .canvas_left(filt_px)
                .canvas_top(filt_py),
        ));

    StackPanel::new()
        .spacing(6.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .children((
            TextBlock::new()
                .text(format!("{title} · {mode_label}"))
                .font_size(12.5)
                .font_weight(FontWeight::SEMI_BOLD)
                .horizontal_alignment(HorizontalAlignment::Center),
            canvas,
            TextBlock::new()
                .text(format!(
                    "Raw ({:+.2}, {:+.2})   Out ({:+.2}, {:+.2})",
                    raw_x, raw_y, filt_x, filt_y
                ))
                .font_family("Consolas")
                .font_size(11.0)
                .foreground(c.muted_text)
                .horizontal_alignment(HorizontalAlignment::Center),
        ))
        .into()
}
