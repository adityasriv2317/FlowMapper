use windows_reactor::*;

use crate::app::ApplicationState;
use crate::controller::{apply_radial_dead_zones, ControlId};
use crate::mapping::SystemAction;
use crate::services::LiveSnapshot;
use crate::ui::gamepad::build_live_gamepad;
use crate::ui::palette::{card_compact, keycap, pill, UiColors};
use crate::ui::{FlowMapperApp, Message};

/// Modern, compact bento-style Live Controls dashboard engineered to fit comfortably
/// above the fold at 1280×860 while preserving every live telemetry readout.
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

    // 1. Slim KPI status strip
    let kpi_strip = Grid::new()
        .columns([
            GridLength::STAR,
            GridLength::STAR,
            GridLength::STAR,
            GridLength::STAR,
        ])
        .column_spacing(8.0)
        .children((
            compact_kpi(
                "CONTROLLER",
                if live.connected {
                    format!("Slot {} · Online", live.slot.unwrap_or(0) + 1)
                } else {
                    "Disconnected".to_string()
                },
                if live.connected {
                    live.battery.summary()
                } else {
                    "Plug in XInput pad".to_string()
                },
                if live.connected { c.success } else { c.muted_text },
                c,
            )
            .grid_column(0),
            compact_kpi(
                "ENGINE",
                if snap.telemetry.paused_by_game.is_some() {
                    "GAME PAUSE".to_string()
                } else if snap.telemetry.injection_enabled {
                    "ACTIVE".to_string()
                } else {
                    "PAUSED".to_string()
                },
                if let Some(ref g) = snap.telemetry.paused_by_game {
                    format!("For {g}")
                } else {
                    format!("{} Hz live poll", snap.telemetry.actual_poll_hz)
                },
                if snap.telemetry.effective_enabled {
                    c.accent
                } else {
                    c.warning
                },
                c,
            )
            .grid_column(1),
            compact_kpi(
                "AUTO OSK",
                if snap.osk.auto_enabled {
                    if snap.osk.focused_is_editable {
                        "Typing Field".to_string()
                    } else {
                        "Monitoring".to_string()
                    }
                } else {
                    "Manual".to_string()
                },
                snap.osk.focused_control_type.clone(),
                if snap.osk.focused_is_editable {
                    c.success
                } else {
                    c.accent
                },
                c,
            )
            .grid_column(2),
            compact_kpi(
                "PROFILE",
                format!("{} combos", draft.combos.iter().filter(|x| x.enabled).count()),
                format!("{} active bindings", draft.assigned_count()),
                c.accent,
                c,
            )
            .grid_column(3),
        ));

    // 2. Left Bento Column: Hero Live Controller Stage + Compact 2-Column Binding Grid
    let pad_view = build_live_gamepad(
        live,
        app.selected_control,
        ptr.trigger_threshold,
        c,
        228.0,
        |ctrl| ctx.message(Message::OpenMappingEditor(ctrl)),
    );

    let pressed_chips: Vec<View> = if live.pressed_buttons.is_empty() {
        vec![TextBlock::new()
            .text("—")
            .font_size(11.5)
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
            .font_size(11.5)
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
            .text("None")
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

    let hero_pad_card = card_compact(
        StackPanel::new().spacing(8.0).children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .children((
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .grid_column(0)
                        .children((
                            TextBlock::new()
                                .text("Controller Stage")
                                .font_size(13.5)
                                .font_weight(FontWeight::SEMI_BOLD),
                            TextBlock::new()
                                .text("Click any control to remap")
                                .font_size(11.0)
                                .foreground(c.muted_text)
                                .vertical_alignment(VerticalAlignment::Center),
                        )),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(6.0)
                        .grid_column(1)
                        .children((
                            Button::new()
                                .content("Keyboard")
                                .padding(Thickness::xy(10.0, 4.0))
                                .on_click(ctx.message(Message::ToggleOsk)),
                            Button::new()
                                .content("Rumble")
                                .padding(Thickness::xy(10.0, 4.0))
                                .is_enabled(live.connected)
                                .on_click(ctx.message(Message::TestRumble {
                                    slot: live.slot.map(|s| s as i32).unwrap_or(-1),
                                    left: 0.45,
                                    right: 0.7,
                                })),
                        )),
                )),
            pad_view,
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR, GridLength::STAR])
                .column_spacing(8.0)
                .children((
                    live_chip_box("PRESSED", pressed_chips, c).grid_column(0),
                    live_chip_box("HELD OUTPUT", held_chips, c).grid_column(1),
                    live_chip_box("ACTIVE CHORD", active_combo_views, c).grid_column(2),
                )),
        )),
    );

    // Compact 2-column button map grid (clickable to edit binding)
    let supported_controls: Vec<ControlId> = ControlId::ALL
        .iter()
        .copied()
        .filter(|ctrl| live.capabilities.supports(*ctrl))
        .collect();
    let half = supported_controls.len().div_ceil(2);
    let mut left_cells: Vec<View> = Vec::new();
    let mut right_cells: Vec<View> = Vec::new();
    for (idx, ctrl) in supported_controls.into_iter().enumerate() {
        let pressed = live.connected && live.is_pressed(ctrl);
        let mapped = draft.get_mapping(ctrl).display_name();
        let chip = Border::new()
            .background(if pressed { c.accent_soft } else { c.subtle_bg })
            .border_brush(if pressed { c.accent } else { c.border })
            .border_thickness(1.0)
            .corner_radius(6.0)
            .content(
                Button::new()
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .background(Color::transparent())
                    .padding(Thickness::xy(8.0, 4.0))
                    .on_click(ctx.message(Message::OpenMappingEditor(ctrl)))
                    .content(
                        Grid::new()
                            .columns([GridLength::Pixel(46.0), GridLength::STAR, GridLength::Auto])
                            .column_spacing(6.0)
                            .children((
                                keycap(ctrl.short_label(), pressed, c).grid_column(0),
                                TextBlock::new()
                                    .text(mapped)
                                    .font_size(11.0)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .grid_column(1),
                                TextBlock::new()
                                    .text(if pressed { "●" } else { "" })
                                    .font_size(10.0)
                                    .foreground(c.accent)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .grid_column(2),
                            )),
                    ),
            )
            .into();
        if idx < half {
            left_cells.push(chip);
        } else {
            right_cells.push(chip);
        }
    }

    let bindings_card = card_compact(
        StackPanel::new().spacing(6.0).children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .children((
                    TextBlock::new()
                        .text("Control Map")
                        .font_size(13.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .grid_column(0),
                    TextBlock::new()
                        .text("Tap a row to edit")
                        .font_size(10.5)
                        .foreground(c.muted_text)
                        .vertical_alignment(VerticalAlignment::Center)
                        .grid_column(1),
                )),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR])
                .column_spacing(6.0)
                .children((
                    StackPanel::new()
                        .spacing(4.0)
                        .grid_column(0)
                        .children(left_cells),
                    StackPanel::new()
                        .spacing(4.0)
                        .grid_column(1)
                        .children(right_cells),
                )),
        )),
    );

    let left_col = StackPanel::new()
        .spacing(10.0)
        .children((hero_pad_card, bindings_card));

    // 3. Right Bento Column: Paired Axes/Triggers + Compact OSK + 4×3 Shortcuts + Slim Feed
    let axes_card = card_compact(
        StackPanel::new().spacing(7.0).children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .children((
                    TextBlock::new()
                        .text("Analog Axes & Triggers")
                        .font_size(13.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .grid_column(0),
                    TextBlock::new()
                        .text("raw / out")
                        .font_family("Consolas")
                        .font_size(10.0)
                        .foreground(c.muted_text)
                        .vertical_alignment(VerticalAlignment::Center)
                        .grid_column(1),
                )),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR])
                .rows([GridLength::Auto, GridLength::Auto, GridLength::Auto])
                .column_spacing(10.0)
                .row_spacing(6.0)
                .children((
                    compact_axis("LS X", live.left_stick.x, lf.x, c)
                        .grid_row(0)
                        .grid_column(0),
                    compact_axis("LS Y", live.left_stick.y, lf.y, c)
                        .grid_row(0)
                        .grid_column(1),
                    compact_axis("RS X", live.right_stick.x, rf.x, c)
                        .grid_row(1)
                        .grid_column(0),
                    compact_axis("RS Y", live.right_stick.y, rf.y, c)
                        .grid_row(1)
                        .grid_column(1),
                    compact_trigger("LT", live.left_trigger, ptr.trigger_threshold, c)
                        .grid_row(2)
                        .grid_column(0),
                    compact_trigger("RT", live.right_trigger, ptr.trigger_threshold, c)
                        .grid_row(2)
                        .grid_column(1),
                )),
        )),
    );

    let osk_card = card_compact(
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
            .padding(Thickness::xy(10.0, 7.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(8.0)
                    .children((
                        StackPanel::new().spacing(1.0).grid_column(0).children((
                            TextBlock::new()
                                .text(format!(
                                    "On-Screen Keyboard · {}",
                                    if snap.osk.typing_mode_active {
                                        "Typing Mode Active"
                                    } else if snap.osk.focused_is_editable {
                                        "Editable Field Focused"
                                    } else {
                                        "Ready"
                                    }
                                ))
                                .font_size(12.0)
                                .font_weight(FontWeight::SEMI_BOLD),
                            TextBlock::new()
                                .text(if snap.osk.typing_mode_active {
                                    "D-Pad move · A type · B back · LT shift · Y enter · LT+Y hide"
                                        .to_string()
                                } else {
                                    format!(
                                        "Focus: {}{}",
                                        snap.osk.focused_control_type,
                                        if snap.osk.focused_name.is_empty() {
                                            String::new()
                                        } else {
                                            format!(" (\"{}\")", snap.osk.focused_name)
                                        }
                                    )
                                })
                                .font_size(10.5)
                                .foreground(c.muted_text)
                                .text_wrapping(TextWrapping::Wrap),
                        )),
                        Button::new()
                            .grid_column(1)
                            .content("Toggle OSK")
                            .padding(Thickness::xy(10.0, 4.0))
                            .style(ButtonStyle::Accent)
                            .vertical_alignment(VerticalAlignment::Center)
                            .on_click(ctx.message(Message::ToggleOsk)),
                    )),
            ),
    );

    let shortcuts_card = card_compact(
        StackPanel::new().spacing(6.0).children((
            TextBlock::new()
                .text("Quick Windows Shortcuts")
                .font_size(13.0)
                .font_weight(FontWeight::SEMI_BOLD),
            Grid::new()
                .columns([
                    GridLength::STAR,
                    GridLength::STAR,
                    GridLength::STAR,
                    GridLength::STAR,
                ])
                .rows([GridLength::Auto, GridLength::Auto, GridLength::Auto])
                .column_spacing(5.0)
                .row_spacing(5.0)
                .children((
                    quick_btn("Start", SystemAction::StartMenu, ctx).grid_row(0).grid_column(0),
                    quick_btn("Actions", SystemAction::ActionCenter, ctx).grid_row(0).grid_column(1),
                    quick_btn("Task View", SystemAction::TaskView, ctx).grid_row(0).grid_column(2),
                    quick_btn("Notifs", SystemAction::NotificationCenter, ctx).grid_row(0).grid_column(3),
                    quick_btn("Search", SystemAction::Search, ctx).grid_row(1).grid_column(0),
                    quick_btn("Desktop", SystemAction::ShowDesktop, ctx).grid_row(1).grid_column(1),
                    quick_btn("Explorer", SystemAction::FileExplorer, ctx).grid_row(1).grid_column(2),
                    quick_btn("Settings", SystemAction::Settings, ctx).grid_row(1).grid_column(3),
                    quick_btn("Clipboard", SystemAction::ClipboardHistory, ctx).grid_row(2).grid_column(0),
                    quick_btn("Snip", SystemAction::Screenshot, ctx).grid_row(2).grid_column(1),
                    quick_btn("Task Mgr", SystemAction::TaskManager, ctx).grid_row(2).grid_column(2),
                    quick_btn("Emoji", SystemAction::EmojiPicker, ctx).grid_row(2).grid_column(3),
                )),
        )),
    );

    let event_items: Vec<View> = if snap.telemetry.recent_events.is_empty() {
        vec![TextBlock::new()
            .text("No activity recorded yet.")
            .font_size(11.0)
            .foreground(c.muted_text)
            .into()]
    } else {
        snap.telemetry
            .recent_events
            .iter()
            .take(8)
            .map(|ev| {
                let badge_color = match ev.category.as_str() {
                    "COMBO" => c.success,
                    "OSK" => c.accent,
                    "GAME" | "HW" => c.warning,
                    _ => c.muted_text,
                };
                Grid::new()
                    .columns([
                        GridLength::Pixel(48.0),
                        GridLength::Pixel(46.0),
                        GridLength::STAR,
                    ])
                    .column_spacing(6.0)
                    .children((
                        TextBlock::new()
                            .text(&ev.timestamp)
                            .font_family("Consolas")
                            .font_size(10.0)
                            .foreground(c.muted_text)
                            .grid_column(0),
                        TextBlock::new()
                            .text(&ev.category)
                            .font_family("Consolas")
                            .font_size(10.0)
                            .font_weight(FontWeight::BOLD)
                            .foreground(badge_color)
                            .grid_column(1),
                        TextBlock::new()
                            .text(&ev.message)
                            .font_size(11.0)
                            .text_wrapping(TextWrapping::Wrap)
                            .grid_column(2),
                    ))
                    .into()
            })
            .collect()
    };

    let feed_card = card_compact(
        StackPanel::new().spacing(5.0).children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .children((
                    TextBlock::new()
                        .text("Activity Feed")
                        .font_size(13.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .grid_column(0),
                    TextBlock::new()
                        .text("Recent events")
                        .font_size(10.5)
                        .foreground(c.muted_text)
                        .vertical_alignment(VerticalAlignment::Center)
                        .grid_column(1),
                )),
            StackPanel::new().spacing(3.0).children(event_items),
        )),
    );

    let right_col = StackPanel::new()
        .spacing(10.0)
        .children((axes_card, osk_card, shortcuts_card, feed_card));

    let bento_grid = Grid::new()
        .columns([GridLength::Star(1.38), GridLength::Star(1.0)])
        .column_spacing(10.0)
        .children((left_col.grid_column(0), right_col.grid_column(1)));

    StackPanel::new()
        .spacing(10.0)
        .children((kpi_strip, bento_grid))
        .into()
}

fn compact_kpi(eyebrow: &str, value: String, subtitle: String, color: Color, c: UiColors) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(8.0)
        .padding(Thickness::xy(11.0, 7.0))
        .content(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(6.0)
                .children((
                    StackPanel::new().spacing(1.0).grid_column(0).children((
                        TextBlock::new()
                            .text(eyebrow)
                            .font_size(9.5)
                            .font_weight(FontWeight::BOLD)
                            .foreground(c.muted_text),
                        TextBlock::new()
                            .text(value)
                            .font_size(13.5)
                            .font_weight(FontWeight::BOLD)
                            .foreground(color),
                    )),
                    TextBlock::new()
                        .text(subtitle)
                        .font_size(10.0)
                        .foreground(c.muted_text)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .grid_column(1),
                )),
        )
}

fn live_chip_box(label: &str, chips: Vec<View>, c: UiColors) -> Border {
    Border::new()
        .background(c.subtle_bg)
        .border_brush(c.border)
        .border_thickness(1.0)
        .corner_radius(6.0)
        .padding(Thickness::xy(8.0, 5.0))
        .content(
            StackPanel::new().spacing(3.0).children((
                TextBlock::new()
                    .text(label)
                    .font_size(9.0)
                    .font_weight(FontWeight::BOLD)
                    .foreground(c.muted_text),
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(4.0)
                    .children(chips),
            )),
        )
}

fn compact_axis(label: &str, raw: f32, filtered: f32, c: UiColors) -> StackPanel {
    let pct = ((raw.clamp(-1.0, 1.0) + 1.0) * 50.0) as f64;
    StackPanel::new().spacing(2.0).children((
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                TextBlock::new()
                    .text(label)
                    .font_size(11.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .grid_column(0),
                TextBlock::new()
                    .text(format!("{:+.2}/{:+.2}", raw, filtered))
                    .font_family("Consolas")
                    .font_size(10.0)
                    .foreground(c.muted_text)
                    .grid_column(1),
            )),
        ProgressBar::new().minimum(0.0).maximum(100.0).value(pct),
    ))
}

fn compact_trigger(label: &str, value: f32, threshold: f32, c: UiColors) -> StackPanel {
    let active = value >= threshold;
    StackPanel::new().spacing(2.0).children((
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                TextBlock::new()
                    .text(label)
                    .font_size(11.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .grid_column(0),
                TextBlock::new()
                    .text(format!("{:.0}%{}", value * 100.0, if active { " ●" } else { "" }))
                    .font_family("Consolas")
                    .font_size(10.0)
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
        .padding(Thickness::xy(6.0, 4.0))
        .content(TextBlock::new().text(label).font_size(11.0))
        .on_click(ctx.message(Message::TriggerSystemAction(action)))
}
