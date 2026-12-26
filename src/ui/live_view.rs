use windows_reactor::*;

use crate::app::ApplicationState;
use crate::controller::{apply_radial_dead_zones, ControlId};
use crate::mapping::SystemAction;
use crate::services::LiveSnapshot;
use crate::ui::gamepad::build_live_gamepad;
use crate::ui::palette::{card, keycap, pill, section_header, UiColors};
use crate::ui::{FlowMapperApp, Message};

pub fn build_live_page(
    app: &ApplicationState,
    snap: &LiveSnapshot,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> View {
    let draft = app.draft();
    let ptr = draft.pointer;
    let live = &snap.state;
    let lf = apply_radial_dead_zones(live.left_stick, ptr.dead_zone, ptr.outer_dead_zone);
    let rf = apply_radial_dead_zones(live.right_stick, ptr.dead_zone, ptr.outer_dead_zone);

    // Top KPI status strip
    let kpi_row = Grid::new()
        .columns([
            GridLength::STAR,
            GridLength::STAR,
            GridLength::STAR,
            GridLength::STAR,
        ])
        .column_spacing(10.0)
        .children((
            kpi_tile(
                "CONTROLLER",
                if live.connected {
                    format!("Slot {} Connected", live.slot.unwrap_or(0) + 1)
                } else {
                    "Disconnected".to_string()
                },
                if live.connected {
                    live.battery.summary()
                } else {
                    "Plug in an Xbox / XInput pad".to_string()
                },
                if live.connected { c.success } else { c.muted_text },
                c,
            )
            .grid_column(0),
            kpi_tile(
                "MAPPING ENGINE",
                if snap.telemetry.paused_by_game.is_some() {
                    "GAME PAUSE".to_string()
                } else if snap.telemetry.injection_enabled {
                    "ACTIVE".to_string()
                } else {
                    "PAUSED".to_string()
                },
                if let Some(ref g) = snap.telemetry.paused_by_game {
                    format!("Paused for {g}")
                } else {
                    format!("{} Hz actual polling", snap.telemetry.actual_poll_hz)
                },
                if snap.telemetry.effective_enabled {
                    c.accent
                } else {
                    c.warning
                },
                c,
            )
            .grid_column(1),
            kpi_tile(
                "AUTO KEYBOARD (OSK)",
                if snap.osk.auto_enabled {
                    if snap.osk.focused_is_editable {
                        "Typing Field".to_string()
                    } else {
                        "Monitoring".to_string()
                    }
                } else {
                    "Off".to_string()
                },
                format!("Focus: {}", snap.osk.focused_control_type),
                if snap.osk.focused_is_editable {
                    c.success
                } else {
                    c.accent
                },
                c,
            )
            .grid_column(2),
            kpi_tile(
                "ACTIVE COMBOS",
                format!("{}", draft.combos.iter().filter(|x| x.enabled).count()),
                format!("{} button mappings", draft.assigned_count()),
                c.accent,
                c,
            )
            .grid_column(3),
        ));

    // Hero dynamic live controller card
    let pad_view = build_live_gamepad(live, app.selected_control, ptr.trigger_threshold, c, 285.0, |ctrl| {
        ctx.message(Message::OpenMappingEditor(ctrl))
    });

    let pressed_chips: Vec<View> = if live.pressed_buttons.is_empty() {
        vec![TextBlock::new()
            .text("No buttons pressed — press controls on your gamepad to see live highlights.")
            .font_size(12.0)
            .foreground(c.muted_text)
            .into()]
    } else {
        live.pressed_buttons
            .iter()
            .map(|ctrl| keycap(ctrl.short_label(), true, c).into())
            .collect()
    };

    let held_chips: Vec<View> = if snap.telemetry.held_outputs.is_empty() {
        vec![TextBlock::new()
            .text("Idle")
            .font_size(12.0)
            .foreground(c.muted_text)
            .into()]
    } else {
        snap.telemetry
            .held_outputs
            .iter()
            .map(|o| pill(o, c.accent_soft, c.accent, c.accent).into())
            .collect()
    };

    let active_combo_views: Vec<View> = if snap.telemetry.active_combos.is_empty() {
        vec![TextBlock::new()
            .text("Hold any combo (e.g. LB + RB for Switch App, Back + Y for Keyboard)")
            .font_size(11.5)
            .foreground(c.muted_text)
            .into()]
    } else {
        snap.telemetry
            .active_combos
            .iter()
            .map(|msg| pill(msg, c.success_soft, c.success, c.success).into())
            .collect()
    };

    let pad_card = card(
        StackPanel::new().spacing(12.0).children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .children((
                    section_header(
                        "Live Controller Display",
                        "Updates in real time. Click any button or trigger to remap it.",
                        c,
                    )
                    .grid_column(0),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .grid_column(1)
                        .children((
                            Button::new()
                                .content("Open Keyboard")
                                .on_click(ctx.message(Message::ToggleOsk)),
                            Button::new()
                                .content("Rumble Test")
                                .is_enabled(live.connected)
                                .on_click(ctx.message(Message::TestRumble {
                                    slot: live.slot.map(|s| s as i32).unwrap_or(-1),
                                    left: 0.45,
                                    right: 0.7,
                                })),
                        )),
                )),
            pad_view,
            // Live active state bar
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    Border::new()
                        .background(c.subtle_bg)
                        .corner_radius(6.0)
                        .padding(10.0)
                        .grid_column(0)
                        .content(
                            StackPanel::new().spacing(6.0).children((
                                TextBlock::new()
                                    .text("PRESSED INPUTS")
                                    .font_size(10.0)
                                    .font_weight(FontWeight::BOLD)
                                    .foreground(c.muted_text),
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(6.0)
                                    .children(pressed_chips),
                            )),
                        ),
                    Border::new()
                        .background(c.subtle_bg)
                        .corner_radius(6.0)
                        .padding(10.0)
                        .grid_column(1)
                        .content(
                            StackPanel::new().spacing(6.0).children((
                                TextBlock::new()
                                    .text("HELD OUTPUTS")
                                    .font_size(10.0)
                                    .font_weight(FontWeight::BOLD)
                                    .foreground(c.muted_text),
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(6.0)
                                    .children(held_chips),
                            )),
                        ),
                    Border::new()
                        .background(c.subtle_bg)
                        .corner_radius(6.0)
                        .padding(10.0)
                        .grid_column(2)
                        .content(
                            StackPanel::new().spacing(6.0).children((
                                TextBlock::new()
                                    .text("ACTIVE CHORD")
                                    .font_size(10.0)
                                    .font_weight(FontWeight::BOLD)
                                    .foreground(c.muted_text),
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(6.0)
                                    .children(active_combo_views),
                            )),
                        ),
                )),
        )),
    );

    // Middle row: Live axes meters + Quick OS & OSK Launcher
    let axes_card = card(
        StackPanel::new().spacing(10.0).children((
            section_header(
                "Analog Axes & Triggers",
                "Raw vs dead-zone filtered positions updated live",
                c,
            ),
            axis_meter("Left Stick X", live.left_stick.x, lf.x, c),
            axis_meter("Left Stick Y", live.left_stick.y, lf.y, c),
            axis_meter("Right Stick X", live.right_stick.x, rf.x, c),
            axis_meter("Right Stick Y", live.right_stick.y, rf.y, c),
            trigger_meter(
                "Left Trigger (LT)",
                live.left_trigger,
                ptr.trigger_threshold,
                c,
            ),
            trigger_meter(
                "Right Trigger (RT)",
                live.right_trigger,
                ptr.trigger_threshold,
                c,
            ),
        )),
    );

    let osk_and_shortcuts_card = card(
        StackPanel::new().spacing(12.0).children((
            section_header(
                "Auto On-Screen Keyboard",
                &snap.osk.last_event,
                c,
            ),
            Border::new()
                .background(if snap.osk.focused_is_editable {
                    c.success_soft
                } else {
                    c.subtle_bg
                })
                .border_brush(if snap.osk.focused_is_editable {
                    c.success
                } else {
                    c.border
                })
                .border_thickness(1.0)
                .corner_radius(6.0)
                .padding(10.0)
                .content(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .children((
                            StackPanel::new().spacing(2.0).grid_column(0).children((
                                TextBlock::new()
                                    .text(format!(
                                        "Focused Element: {} {}",
                                        snap.osk.focused_control_type,
                                        if snap.osk.focused_name.is_empty() {
                                            String::new()
                                        } else {
                                            format!("(\"{}\")", snap.osk.focused_name)
                                        }
                                    ))
                                    .font_size(12.0)
                                    .font_weight(FontWeight::SEMI_BOLD),
                                TextBlock::new()
                                    .text(if snap.osk.focused_is_editable {
                                        "Editable text field detected — keyboard ready for typing"
                                    } else {
                                        "Click any text box to auto-open the keyboard"
                                    })
                                    .font_size(11.0)
                                    .foreground(c.muted_text),
                            )),
                            Button::new()
                                .grid_column(1)
                                .content("Toggle OSK")
                                .style(ButtonStyle::Accent)
                                .on_click(ctx.message(Message::ToggleOsk)),
                        )),
                ),
            section_header(
                "Quick Windows Shortcuts",
                "Test or launch system actions right from here",
                c,
            ),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR, GridLength::STAR])
                .rows([
                    GridLength::Auto,
                    GridLength::Auto,
                    GridLength::Auto,
                    GridLength::Auto,
                ])
                .column_spacing(6.0)
                .row_spacing(6.0)
                .children((
                    quick_btn("Start Menu", SystemAction::StartMenu, ctx).grid_row(0).grid_column(0),
                    quick_btn("Action Center", SystemAction::ActionCenter, ctx).grid_row(0).grid_column(1),
                    quick_btn("Task View", SystemAction::TaskView, ctx).grid_row(0).grid_column(2),
                    quick_btn("Notifications", SystemAction::NotificationCenter, ctx).grid_row(1).grid_column(0),
                    quick_btn("Search", SystemAction::Search, ctx).grid_row(1).grid_column(1),
                    quick_btn("Show Desktop", SystemAction::ShowDesktop, ctx).grid_row(1).grid_column(2),
                    quick_btn("Explorer", SystemAction::FileExplorer, ctx).grid_row(2).grid_column(0),
                    quick_btn("Settings", SystemAction::Settings, ctx).grid_row(2).grid_column(1),
                    quick_btn("Clipboard", SystemAction::ClipboardHistory, ctx).grid_row(2).grid_column(2),
                    quick_btn("Screenshot", SystemAction::Screenshot, ctx).grid_row(3).grid_column(0),
                    quick_btn("Task Manager", SystemAction::TaskManager, ctx).grid_row(3).grid_column(1),
                    quick_btn("Emoji Picker", SystemAction::EmojiPicker, ctx).grid_row(3).grid_column(2),
                )),
        )),
    );

    let mid_row = Grid::new()
        .columns([GridLength::STAR, GridLength::STAR])
        .column_spacing(14.0)
        .children((axes_card.grid_column(0), osk_and_shortcuts_card.grid_column(1)));

    // Live control state matrix + Event Feed
    let mut matrix_items: Vec<View> = Vec::new();
    for &ctrl in ControlId::ALL {
        if !live.capabilities.supports(ctrl) {
            continue;
        }
        let pressed = live.connected && live.is_pressed(ctrl);
        let mapped = draft.get_mapping(ctrl).display_name();
        matrix_items.push(
            Border::new()
                .background(if pressed { c.accent_soft } else { c.subtle_bg })
                .border_brush(if pressed { c.accent } else { c.border })
                .border_thickness(1.0)
                .corner_radius(6.0)
                .padding(Thickness::xy(10.0, 6.0))
                .margin(Thickness::new(0.0, 0.0, 0.0, 4.0))
                .content(
                    Grid::new()
                        .columns([
                            GridLength::Pixel(56.0),
                            GridLength::STAR,
                            GridLength::Auto,
                        ])
                        .column_spacing(8.0)
                        .children((
                            keycap(ctrl.short_label(), pressed, c).grid_column(0),
                            TextBlock::new()
                                .text(mapped)
                                .font_size(12.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .grid_column(1),
                            TextBlock::new()
                                .text(if pressed { "ON" } else { "—" })
                                .font_size(11.0)
                                .font_weight(FontWeight::BOLD)
                                .foreground(if pressed { c.accent } else { c.muted_text })
                                .vertical_alignment(VerticalAlignment::Center)
                                .grid_column(2),
                        )),
                )
                .into(),
        );
    }

    let event_items: Vec<View> = if snap.telemetry.recent_events.is_empty() {
        vec![TextBlock::new()
            .text("No activity recorded yet.")
            .font_size(12.0)
            .foreground(c.muted_text)
            .into()]
    } else {
        snap.telemetry
            .recent_events
            .iter()
            .take(14)
            .map(|ev| {
                let badge_color = match ev.category.as_str() {
                    "COMBO" => c.success,
                    "OSK" => c.accent,
                    "GAME" | "HW" => c.warning,
                    _ => c.muted_text,
                };
                Grid::new()
                    .columns([
                        GridLength::Pixel(54.0),
                        GridLength::Pixel(58.0),
                        GridLength::STAR,
                    ])
                    .column_spacing(8.0)
                    .margin(Thickness::new(0.0, 0.0, 0.0, 3.0))
                    .children((
                        TextBlock::new()
                            .text(&ev.timestamp)
                            .font_family("Consolas")
                            .font_size(11.0)
                            .foreground(c.muted_text)
                            .grid_column(0),
                        TextBlock::new()
                            .text(&ev.category)
                            .font_family("Consolas")
                            .font_size(10.5)
                            .font_weight(FontWeight::BOLD)
                            .foreground(badge_color)
                            .grid_column(1),
                        TextBlock::new()
                            .text(&ev.message)
                            .font_size(12.0)
                            .text_wrapping(TextWrapping::Wrap)
                            .grid_column(2),
                    ))
                    .into()
            })
            .collect()
    };

    let bottom_row = Grid::new()
        .columns([GridLength::STAR, GridLength::STAR])
        .column_spacing(14.0)
        .children((
            card(
                StackPanel::new().spacing(8.0).children((
                    section_header(
                        "All Controls Live Table",
                        "Every XInput control and its assigned output action",
                        c,
                    ),
                    StackPanel::new().spacing(2.0).children(matrix_items),
                )),
            )
            .grid_column(0),
            card(
                StackPanel::new().spacing(8.0).children((
                    section_header(
                        "Real-Time Activity Feed",
                        "Live log of injected inputs, chords, OSK launches & hardware events",
                        c,
                    ),
                    StackPanel::new().spacing(2.0).children(event_items),
                )),
            )
            .grid_column(1),
        ));

    StackPanel::new()
        .spacing(14.0)
        .children((kpi_row, pad_card, mid_row, bottom_row))
        .into()
}

fn kpi_tile(eyebrow: &str, value: String, subtitle: String, color: Color, c: UiColors) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(8.0)
        .padding(Thickness::xy(14.0, 10.0))
        .content(
            StackPanel::new().spacing(2.0).children((
                TextBlock::new()
                    .text(eyebrow)
                    .font_size(10.0)
                    .font_weight(FontWeight::BOLD)
                    .foreground(c.muted_text),
                TextBlock::new()
                    .text(value)
                    .font_size(15.0)
                    .font_weight(FontWeight::BOLD)
                    .foreground(color),
                TextBlock::new()
                    .text(subtitle)
                    .font_size(11.0)
                    .foreground(c.muted_text),
            )),
        )
}

fn axis_meter(label: &str, raw: f32, filtered: f32, c: UiColors) -> StackPanel {
    let pct = ((raw.clamp(-1.0, 1.0) + 1.0) * 50.0) as f64;
    StackPanel::new().spacing(3.0).children((
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                TextBlock::new().text(label).font_size(12.0).grid_column(0),
                TextBlock::new()
                    .text(format!("raw {:+.2}  ·  out {:+.2}", raw, filtered))
                    .font_family("Consolas")
                    .font_size(11.0)
                    .foreground(c.muted_text)
                    .grid_column(1),
            )),
        ProgressBar::new().minimum(0.0).maximum(100.0).value(pct),
    ))
}

fn trigger_meter(label: &str, value: f32, threshold: f32, c: UiColors) -> StackPanel {
    let active = value >= threshold;
    StackPanel::new().spacing(3.0).children((
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                TextBlock::new().text(label).font_size(12.0).grid_column(0),
                TextBlock::new()
                    .text(format!(
                        "{:.0}%{}",
                        value * 100.0,
                        if active { "  ● TRIGGERED" } else { "" }
                    ))
                    .font_family("Consolas")
                    .font_size(11.0)
                    .foreground(if active { c.accent } else { c.muted_text })
                    .grid_column(1),
            )),
        ProgressBar::new()
            .minimum(0.0)
            .maximum(100.0)
            .value((value.clamp(0.0, 1.0) * 100.0) as f64),
    ))
}

fn quick_btn(label: &str, action: SystemAction, ctx: &mut ViewContext<FlowMapperApp>) -> Button {
    Button::new()
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .content(label)
        .on_click(ctx.message(Message::TriggerSystemAction(action)))
}
