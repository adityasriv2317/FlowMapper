use std::rc::Rc;
use windows_reactor::*;

use crate::app::ApplicationState;
use crate::configuration::{config_dir, AppSettings, ThemeMode};
use crate::controller::{apply_radial_dead_zones, ControlGroup, ControlId, StickId, StickMode};
use crate::game_guard::GameRule;
use crate::osk::OskKeyboardKind;
use crate::services::LiveSnapshot;
use crate::ui::gamepad::{build_live_gamepad, build_stick_visualizer};
use crate::ui::palette::{card, card_compact, keycap, pill, section_header, UiColors};
use crate::ui::{FlowMapperApp, Message};
use crate::updater::{
    UpdateStatus, APP_VERSION, GITHUB_ISSUES_URL, GITHUB_RELEASES_URL, GITHUB_REPO_URL,
};

// =========================================================================
// CONFIGURE PAGE
// =========================================================================

pub fn build_configure_page(
    app: &ApplicationState,
    snap: &LiveSnapshot,
    mapping_tab: usize,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> View {
    let draft = app.draft();
    let live = &snap.state;

    let toolbar = Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(10.0)
        .children((
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .grid_column(0)
                .children((
                    tab_btn("All", mapping_tab == 0, ctx.message(Message::SetMappingTab(0))),
                    tab_btn("Shoulder", mapping_tab == 1, ctx.message(Message::SetMappingTab(1))),
                    tab_btn("Sticks", mapping_tab == 2, ctx.message(Message::SetMappingTab(2))),
                    tab_btn("Face", mapping_tab == 3, ctx.message(Message::SetMappingTab(3))),
                    tab_btn("D-Pad", mapping_tab == 4, ctx.message(Message::SetMappingTab(4))),
                )),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .grid_column(1)
                .children((
                    Button::new()
                        .content("Recommended")
                        .on_click(ctx.message(Message::ApplyRecommendedDefaults)),
                    Button::new()
                        .content("Undo")
                        .is_enabled(app.can_undo())
                        .on_click(ctx.message(Message::Undo)),
                    Button::new()
                        .content("Apply")
                        .style(if app.is_dirty() {
                            ButtonStyle::Accent
                        } else {
                            ButtonStyle::Default
                        })
                        .is_enabled(app.is_dirty())
                        .on_click(ctx.message(Message::Apply)),
                )),
        ));

    let mut groups: Vec<View> = Vec::new();
    if mapping_tab == 0 || mapping_tab == 1 {
        groups.push(mapping_group_card(
            "Shoulder & System",
            "Bumpers, triggers, Back/Start menu & hardware slots",
            ControlGroup::ShoulderAndSystem,
            app,
            snap,
            c,
            ctx,
        ));
    }
    if mapping_tab == 0 || mapping_tab == 2 {
        let stick_modes: Vec<&str> = StickMode::ALL.iter().map(|m| m.display_name()).collect();
        groups.push(
            card(
                StackPanel::new().spacing(8.0).children((
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Pixel(165.0)])
                        .children((
                            section_header("Left Stick", "Movement / pointer / scroll mode & L3 click", c)
                                .grid_column(0),
                            ComboBox::new()
                                .grid_column(1)
                                .items_source(stick_modes.clone())
                                .selected_index(draft.left_stick_mode.to_index() as usize)
                                .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                                    Message::SetStickMode(
                                        StickId::Left,
                                        StickMode::from_index(idx.unwrap_or(0) as i32),
                                    )
                                })),
                        )),
                    mapping_rows(ControlGroup::LeftStick, app, snap, c, ctx),
                )),
            )
            .into(),
        );
        groups.push(
            card(
                StackPanel::new().spacing(8.0).children((
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Pixel(165.0)])
                        .children((
                            section_header("Right Stick", "Scroll / pointer / arrow mode & R3 click", c)
                                .grid_column(0),
                            ComboBox::new()
                                .grid_column(1)
                                .items_source(stick_modes)
                                .selected_index(draft.right_stick_mode.to_index() as usize)
                                .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                                    Message::SetStickMode(
                                        StickId::Right,
                                        StickMode::from_index(idx.unwrap_or(0) as i32),
                                    )
                                })),
                        )),
                    mapping_rows(ControlGroup::RightStick, app, snap, c, ctx),
                )),
            )
            .into(),
        );
    }
    if mapping_tab == 0 || mapping_tab == 3 {
        groups.push(mapping_group_card(
            "Face Buttons",
            "A, B, X, Y primary actions",
            ControlGroup::FaceButtons,
            app,
            snap,
            c,
            ctx,
        ));
    }
    if mapping_tab == 0 || mapping_tab == 4 {
        groups.push(mapping_group_card(
            "D-Pad",
            "Directional pad arrows or custom keys",
            ControlGroup::DPad,
            app,
            snap,
            c,
            ctx,
        ));
    }

    let left_col = StackPanel::new().spacing(12.0).children(groups);

    let pad_preview = build_live_gamepad(
        live,
        app.selected_control,
        draft.pointer.trigger_threshold,
        c,
        220.0,
        |ctrl| ctx.message(Message::OpenMappingEditor(ctrl)),
    );

    let right_col = StackPanel::new().spacing(12.0).children((
        card(
            StackPanel::new().spacing(10.0).children((
                section_header(
                    "Interactive Preview",
                    "Click any button on the controller to edit its binding",
                    c,
                ),
                pad_preview,
                TextBlock::new()
                    .text(format!(
                        "LS ({:+.2}, {:+.2})  RS ({:+.2}, {:+.2})  LT {:.0}%  RT {:.0}%",
                        live.left_stick.x,
                        live.left_stick.y,
                        live.right_stick.x,
                        live.right_stick.y,
                        live.left_trigger * 100.0,
                        live.right_trigger * 100.0,
                    ))
                    .font_family("Consolas")
                    .font_size(11.0)
                    .foreground(c.muted_text)
                    .horizontal_alignment(HorizontalAlignment::Center),
            )),
        ),
        card(
            StackPanel::new().spacing(8.0).children((
                section_header("Profile Quick Actions", "Import, export or clear mappings", c),
                Grid::new()
                    .columns([GridLength::STAR, GridLength::STAR])
                    .rows([GridLength::Auto, GridLength::Auto])
                    .column_spacing(8.0)
                    .row_spacing(8.0)
                    .children((
                        Button::new()
                            .grid_row(0)
                            .grid_column(0)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .content("Export JSON...")
                            .on_click(ctx.message(Message::ExportProfile)),
                        Button::new()
                            .grid_row(0)
                            .grid_column(1)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .content("Import JSON...")
                            .on_click(ctx.message(Message::ImportProfile)),
                        Button::new()
                            .grid_row(1)
                            .grid_column(0)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .content("Clear Mappings")
                            .on_click(ctx.message(Message::RequestClearMappings)),
                        Button::new()
                            .grid_row(1)
                            .grid_column(1)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .content("View Combos →")
                            .on_click(ctx.message(Message::Navigate("combos".into()))),
                    )),
            )),
        ),
    ));

    let mut top_items: Vec<View> = Vec::new();
    if let Some(warn) = app.duplicate_warning() {
        top_items.push(
            InfoBar::new()
                .is_open(true)
                .is_closable(false)
                .severity(InfoBarSeverity::Warning)
                .title("Duplicate Outputs Detected")
                .message(warn)
                .into(),
        );
    }
    top_items.push(toolbar.into());
    top_items.push(
        Grid::new()
            .columns([GridLength::Star(1.25), GridLength::Star(1.0)])
            .column_spacing(14.0)
            .children((left_col.grid_column(0), right_col.grid_column(1)))
            .into(),
    );

    StackPanel::new().spacing(12.0).children(top_items).into()
}

fn tab_btn(label: &str, selected: bool, on_click: Callback<()>) -> Button {
    Button::new()
        .content(label)
        .style(if selected {
            ButtonStyle::Accent
        } else {
            ButtonStyle::Subtle
        })
        .on_click(on_click)
}

fn mapping_group_card(
    title: &str,
    subtitle: &str,
    group: ControlGroup,
    app: &ApplicationState,
    snap: &LiveSnapshot,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> View {
    card(
        StackPanel::new().spacing(8.0).children((
            section_header(title, subtitle, c),
            mapping_rows(group, app, snap, c, ctx),
        )),
    )
    .into()
}

fn mapping_rows(
    group: ControlGroup,
    app: &ApplicationState,
    snap: &LiveSnapshot,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> StackPanel {
    let draft = app.draft();
    let live = &snap.state;
    let rows: Vec<View> = ControlId::ALL
        .iter()
        .copied()
        .filter(|ctrl| ctrl.group() == group)
        .map(|ctrl| {
            let supported = live.capabilities.supports(ctrl);
            let pressed = live.connected && supported && live.is_pressed(ctrl);
            let action = draft.get_mapping(ctrl);
            let selected = app.selected_control == Some(ctrl);
            let bg = if pressed {
                c.accent_soft
            } else if selected {
                c.subtle_bg
            } else {
                Color::transparent()
            };

            Border::new()
                .background(bg)
                .border_brush(if pressed || selected { c.accent } else { c.border })
                .border_thickness(if pressed || selected { 1.5 } else { 1.0 })
                .corner_radius(6.0)
                .padding(Thickness::xy(10.0, 6.0))
                .content(
                    Grid::new()
                        .columns([
                            GridLength::Pixel(64.0),
                            GridLength::STAR,
                            GridLength::Auto,
                            GridLength::Auto,
                        ])
                        .column_spacing(10.0)
                        .children((
                            keycap(ctrl.short_label(), pressed, c).grid_column(0),
                            StackPanel::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .grid_column(1)
                                .children((
                                    TextBlock::new()
                                        .text(ctrl.display_name())
                                        .font_size(12.5)
                                        .font_weight(if pressed {
                                            FontWeight::SEMI_BOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .opacity(if supported { 1.0 } else { 0.5 }),
                                    if pressed {
                                        TextBlock::new()
                                            .text("● PRESSED")
                                            .font_size(10.0)
                                            .font_weight(FontWeight::BOLD)
                                            .foreground(c.accent)
                                    } else {
                                        TextBlock::new().text("").font_size(1.0)
                                    },
                                )),
                            TextBlock::new()
                                .text(if supported {
                                    action.detail_name()
                                } else {
                                    "Unavailable (XInput)".to_string()
                                })
                                .font_size(12.0)
                                .font_weight(if action.is_assigned() {
                                    FontWeight::SEMI_BOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .foreground(if !supported || !action.is_assigned() {
                                    c.muted_text
                                } else {
                                    c.accent
                                })
                                .vertical_alignment(VerticalAlignment::Center)
                                .grid_column(2),
                            Button::new()
                                .grid_column(3)
                                .content("Edit")
                                .is_enabled(supported)
                                .on_click(ctx.message(Message::OpenMappingEditor(ctrl))),
                        )),
                )
                .into()
        })
        .collect();

    StackPanel::new().spacing(5.0).children(rows)
}

// =========================================================================
// COMBOS & SHORTCUTS PAGE
// =========================================================================

pub fn build_combos_page(
    app: &ApplicationState,
    snap: &LiveSnapshot,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> View {
    let draft = app.draft();

    let header_bar = card_compact(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(10.0)
            .children((
                section_header(
                    "Button Combos & Windows Shortcuts",
                    "Hold two or more controller buttons simultaneously to switch apps, open Start, Action Center, OSK, close apps, and more. Chords automatically suppress their individual button actions while active.",
                    c,
                )
                .grid_column(0),
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(6.0)
                    .vertical_alignment(VerticalAlignment::Center)
                    .grid_column(1)
                    .children((
                        Button::new()
                            .content("+ New Combo")
                            .style(ButtonStyle::Accent)
                            .on_click(ctx.message(Message::OpenNewComboEditor)),
                        Button::new()
                            .content("Restore Defaults")
                            .on_click(ctx.message(Message::ResetDefaultCombos)),
                        Button::new()
                            .content("Apply")
                            .is_enabled(app.is_dirty())
                            .style(if app.is_dirty() {
                                ButtonStyle::Accent
                            } else {
                                ButtonStyle::Default
                            })
                            .on_click(ctx.message(Message::Apply)),
                    )),
            )),
    );

    let mut rows: Vec<View> = Vec::new();
    for combo in &draft.combos {
        let is_active = combo.enabled
            && combo.buttons.len() >= 2
            && combo
                .buttons
                .iter()
                .all(|b| snap.state.connected && snap.state.is_pressed(*b));
        let id_toggle = combo.id.clone();
        let id_edit = combo.id.clone();
        let id_del = combo.id.clone();
        let action_for_test = combo.action;

        let button_chips: Vec<View> = combo
            .buttons
            .iter()
            .map(|b| keycap(b.short_label(), snap.state.is_pressed(*b), c).into())
            .collect();

        let can_test = matches!(
            action_for_test,
            crate::mapping::OutputAction::SystemAction { .. }
        );

        rows.push(
            card_compact(
                Grid::new()
                    .columns([
                        GridLength::Pixel(62.0),
                        GridLength::Pixel(210.0),
                        GridLength::STAR,
                        GridLength::Auto,
                    ])
                    .column_spacing(12.0)
                    .children((
                        ToggleSwitch::new()
                            .grid_column(0)
                            .is_on(combo.enabled)
                            .vertical_alignment(VerticalAlignment::Center)
                            .on_toggled(ctx.callback(move |on: bool| {
                                Message::ToggleCombo {
                                    id: id_toggle.clone(),
                                    enabled: on,
                                }
                            })),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(5.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .grid_column(1)
                            .children(button_chips),
                        StackPanel::new()
                            .spacing(1.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .grid_column(2)
                            .children((
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(8.0)
                                    .children((
                                        TextBlock::new()
                                            .text(&combo.name)
                                            .font_size(13.0)
                                            .font_weight(FontWeight::SEMI_BOLD),
                                        if is_active {
                                            View::from(pill(
                                                "ACTIVE",
                                                c.success_soft,
                                                c.success,
                                                c.success,
                                            ))
                                        } else {
                                            TextBlock::new().text("").into()
                                        },
                                    )),
                                TextBlock::new()
                                    .text(combo.action.detail_name())
                                    .font_size(11.5)
                                    .foreground(if combo.enabled { c.accent } else { c.muted_text }),
                            )),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .grid_column(3)
                            .children((
                                if can_test {
                                    if let crate::mapping::OutputAction::SystemAction { action } =
                                        action_for_test
                                    {
                                        View::from(
                                            Button::new()
                                                .content("Test")
                                                .on_click(ctx.message(Message::TriggerSystemAction(action))),
                                        )
                                    } else {
                                        TextBlock::new().text("").into()
                                    }
                                } else {
                                    TextBlock::new().text("").into()
                                },
                                Button::new()
                                    .content("Edit")
                                    .on_click(ctx.message(Message::OpenEditComboEditor(id_edit))),
                                Button::new()
                                    .content("Delete")
                                    .on_click(ctx.message(Message::DeleteCombo(id_del))),
                            )),
                    )),
            )
            .into(),
        );
    }

    if rows.is_empty() {
        rows.push(
            card(
                TextBlock::new()
                    .text("No combos configured yet. Click '+ New Combo' or 'Restore Defaults'.")
                    .foreground(c.muted_text),
            )
            .into(),
        );
    }

    let tip = InfoBar::new()
        .is_open(true)
        .is_closable(false)
        .severity(InfoBarSeverity::Informational)
        .title("Pro Tip: Pause hotkeys work both ways")
        .message("The 'Pause / Resume Mapping' combo (default: L3 + R3) stays active even when mapping is paused, so you can always resume from the couch without touching a mouse.");

    let mut all = vec![header_bar.into(), tip.into()];
    all.extend(rows);
    StackPanel::new().spacing(8.0).children(all).into()
}

// =========================================================================
// POINTER & STICKS PAGE
// =========================================================================

pub fn build_pointer_page(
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

    let viz_card = card(
        StackPanel::new().spacing(12.0).children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .children((
                    section_header(
                        "Live Stick Dead-Zone Visualizer",
                        "Hollow ring = raw hardware input  ·  Solid dot = filtered output  ·  Amber ring = inner dead zone",
                        c,
                    )
                    .grid_column(0),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(6.0)
                        .grid_column(1)
                        .children((
                            Button::new()
                                .content("Reset Defaults")
                                .on_click(ctx.message(Message::ResetPointer)),
                            Button::new()
                                .content("Apply")
                                .is_enabled(app.is_dirty())
                                .style(if app.is_dirty() {
                                    ButtonStyle::Accent
                                } else {
                                    ButtonStyle::Default
                                })
                                .on_click(ctx.message(Message::Apply)),
                        )),
                )),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR])
                .column_spacing(18.0)
                .children((
                    build_stick_visualizer(
                        "Left Stick",
                        draft.left_stick_mode.display_name(),
                        live.left_stick.x,
                        live.left_stick.y,
                        lf.x,
                        lf.y,
                        ptr.dead_zone,
                        ptr.outer_dead_zone,
                        c,
                    ),
                    build_stick_visualizer(
                        "Right Stick",
                        draft.right_stick_mode.display_name(),
                        live.right_stick.x,
                        live.right_stick.y,
                        rf.x,
                        rf.y,
                        ptr.dead_zone,
                        ptr.outer_dead_zone,
                        c,
                    ),
                )),
        )),
    );

    let tuning_card = card(
        StackPanel::new().spacing(14.0).children((
            section_header("Pointer & Trigger Response", "Fine-tune feel and precision", c),
            slider_row(
                "Pointer Sensitivity",
                &format!("{:.2}×", ptr.sensitivity),
                0.2,
                4.0,
                0.05,
                ptr.sensitivity as f64,
                c,
                ctx.callback(|v: f64| Message::SetSensitivity(v as f32)),
            ),
            slider_row(
                "Inner Radial Dead Zone",
                &format!("{:.0}%", ptr.dead_zone * 100.0),
                0.0,
                0.40,
                0.01,
                ptr.dead_zone as f64,
                c,
                ctx.callback(|v: f64| Message::SetDeadZone(v as f32)),
            ),
            slider_row(
                "Outer Radial Dead Zone",
                &format!("{:.0}%", ptr.outer_dead_zone * 100.0),
                0.70,
                1.0,
                0.01,
                ptr.outer_dead_zone as f64,
                c,
                ctx.callback(|v: f64| Message::SetOuterDeadZone(v as f32)),
            ),
            slider_row(
                "Scroll Speed",
                &format!("{:.0} notches/s", ptr.scroll_speed),
                2.0,
                30.0,
                1.0,
                ptr.scroll_speed as f64,
                c,
                ctx.callback(|v: f64| Message::SetScrollSpeed(v as f32)),
            ),
            slider_row(
                "Trigger Press Threshold (LT / RT)",
                &format!("{:.0}%", ptr.trigger_threshold * 100.0),
                0.10,
                0.90,
                0.05,
                ptr.trigger_threshold as f64,
                c,
                ctx.callback(|v: f64| Message::SetTriggerThreshold(v as f32)),
            ),
            slider_row(
                "Acceleration Curve Exponent",
                &format!("{:.2}", ptr.acceleration_exponent),
                1.10,
                2.50,
                0.05,
                ptr.acceleration_exponent as f64,
                c,
                ctx.callback(|v: f64| Message::SetAccelExponent(v as f32)),
            ),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(22.0)
                .children((
                    CheckBox::new()
                        .content("Enable Pointer Acceleration")
                        .is_checked(ptr.acceleration_enabled)
                        .on_is_checked_changed(ctx.callback(|v: Option<bool>| {
                            Message::SetAccelEnabled(v.unwrap_or(false))
                        })),
                    CheckBox::new()
                        .content("Invert X Axis")
                        .is_checked(ptr.invert_x)
                        .on_is_checked_changed(ctx.callback(|v: Option<bool>| {
                            Message::SetInvertX(v.unwrap_or(false))
                        })),
                    CheckBox::new()
                        .content("Invert Y Axis")
                        .is_checked(ptr.invert_y)
                        .on_is_checked_changed(ctx.callback(|v: Option<bool>| {
                            Message::SetInvertY(v.unwrap_or(false))
                        })),
                )),
        )),
    );

    StackPanel::new()
        .spacing(12.0)
        .children((viz_card, tuning_card))
        .into()
}

#[allow(clippy::too_many_arguments)]
fn slider_row(
    label: &str,
    value_text: &str,
    min: f64,
    max: f64,
    step: f64,
    val: f64,
    c: UiColors,
    on_change: Callback<f64>,
) -> StackPanel {
    StackPanel::new().spacing(2.0).children((
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                TextBlock::new().text(label).font_size(12.5).grid_column(0),
                TextBlock::new()
                    .text(value_text)
                    .font_family("Consolas")
                    .font_size(12.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .foreground(c.accent)
                    .grid_column(1),
            )),
        Slider::new()
            .minimum(min)
            .maximum(max)
            .step_frequency(step)
            .value(val)
            .on_value_changed(on_change),
    ))
}

// =========================================================================
// PROFILES PAGE
// =========================================================================

pub fn build_profiles_page(
    app: &ApplicationState,
    new_profile_name: &str,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> View {
    let active_name = app.draft().profile_name.as_str();

    let create_card = card(
        StackPanel::new().spacing(10.0).children((
            section_header(
                "Create or Duplicate Profile",
                format!("Stored in {}", config_dir().display()),
                c,
            ),
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto, GridLength::Auto])
                .column_spacing(8.0)
                .children((
                    TextBox::new()
                        .grid_column(0)
                        .placeholder_text("Enter profile name (e.g. Couch Media, Desktop, Browser)...")
                        .text(new_profile_name)
                        .on_text_changed(ctx.callback(|s: Rc<str>| {
                            Message::SetNewProfileName(s.to_string())
                        })),
                    Button::new()
                        .grid_column(1)
                        .content("New Default")
                        .on_click(ctx.message(Message::CreateProfile { copy_current: false })),
                    Button::new()
                        .grid_column(2)
                        .content("Duplicate Current")
                        .style(ButtonStyle::Accent)
                        .on_click(ctx.message(Message::CreateProfile { copy_current: true })),
                )),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    Button::new()
                        .content("Import JSON...")
                        .on_click(ctx.message(Message::ImportProfile)),
                    Button::new()
                        .content("Export Current JSON...")
                        .on_click(ctx.message(Message::ExportProfile)),
                    Button::new()
                        .content("Open Profiles Folder")
                        .on_click(ctx.message(Message::OpenConfigFolder)),
                )),
        )),
    );

    let list_rows: Vec<View> = app
        .profiles
        .iter()
        .map(|name| {
            let is_active = name == active_name;
            let n_switch = name.clone();
            let n_del = name.clone();
            card_compact(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(10.0)
                    .children((
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(10.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .grid_column(0)
                            .children((
                                TextBlock::new()
                                    .text(name)
                                    .font_size(13.5)
                                    .font_weight(if is_active {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight::NORMAL
                                    }),
                                if is_active {
                                    View::from(pill("ACTIVE", c.accent_soft, c.accent, c.accent))
                                } else {
                                    TextBlock::new().text("").into()
                                },
                            )),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .grid_column(1)
                            .children((
                                Button::new()
                                    .content(if is_active { "Loaded" } else { "Switch" })
                                    .is_enabled(!is_active)
                                    .style(if is_active {
                                        ButtonStyle::Default
                                    } else {
                                        ButtonStyle::Accent
                                    })
                                    .on_click(ctx.message(Message::SwitchProfile(n_switch))),
                                Button::new()
                                    .content("Delete")
                                    .is_enabled(app.profiles.len() > 1)
                                    .on_click(ctx.message(Message::RequestDeleteProfile(n_del))),
                            )),
                    )),
            )
            .into()
        })
        .collect();

    let mut children = vec![create_card.into()];
    children.extend(list_rows);
    StackPanel::new().spacing(10.0).children(children).into()
}

// =========================================================================
// DEVICES & TEST PAGE
// =========================================================================

pub fn build_devices_page(
    app: &ApplicationState,
    snap: &LiveSnapshot,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> View {
    let pref = app.draft().controller.preferred_device_id.as_deref();
    let live = &snap.state;
    let thresh = app.draft().pointer.trigger_threshold;

    let auto_card = card_compact(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                section_header(
                    "Controller Selection Mode",
                    "Auto-selects the first connected XInput slot, or pin a specific slot below.",
                    c,
                )
                .grid_column(0),
                Button::new()
                    .grid_column(1)
                    .content(if pref.is_none() { "✓ Auto-Select Active" } else { "Use Auto-Select" })
                    .style(if pref.is_none() {
                        ButtonStyle::Accent
                    } else {
                        ButtonStyle::Default
                    })
                    .on_click(ctx.message(Message::SelectDevice(None))),
            )),
    );

    let dev_cards: Vec<View> = snap
        .devices
        .iter()
        .map(|d| {
            let is_pinned = pref == Some(d.id.as_str());
            let dev_id = d.id.clone();
            let slot = d.slot as i32;
            card_compact(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(10.0)
                    .children((
                        StackPanel::new().spacing(3.0).grid_column(0).children((
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(8.0)
                                .children((
                                    TextBlock::new()
                                        .text(format!("{} {}", if d.connected { "●" } else { "○" }, d.name))
                                        .font_size(13.5)
                                        .font_weight(FontWeight::SEMI_BOLD)
                                        .foreground(if d.connected { c.success } else { c.muted_text }),
                                    if is_pinned {
                                        View::from(pill("PINNED", c.accent_soft, c.accent, c.accent))
                                    } else {
                                        TextBlock::new().text("").into()
                                    },
                                )),
                            TextBlock::new()
                                .text(format!("Battery / Power: {}  ·  ID: {}", d.battery.summary(), d.id))
                                .font_size(11.5)
                                .foreground(c.muted_text),
                        )),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .grid_column(1)
                            .children((
                                Button::new()
                                    .content("Light Rumble")
                                    .is_enabled(d.connected)
                                    .on_click(ctx.message(Message::TestRumble {
                                        slot,
                                        left: 0.2,
                                        right: 0.75,
                                    })),
                                Button::new()
                                    .content("Strong Rumble")
                                    .is_enabled(d.connected)
                                    .on_click(ctx.message(Message::TestRumble {
                                        slot,
                                        left: 0.9,
                                        right: 0.4,
                                    })),
                                Button::new()
                                    .content(if is_pinned { "Pinned" } else { "Pin Slot" })
                                    .on_click(ctx.message(Message::SelectDevice(Some(dev_id)))),
                            )),
                    )),
            )
            .into()
        })
        .collect();

    let trig_card = card(
        StackPanel::new().spacing(10.0).children((
            section_header(
                "Analog Trigger Depth Test",
                format!("Threshold currently set to {:.0}%", thresh * 100.0),
                c,
            ),
            TextBlock::new()
                .text(format!("Left Trigger (LT): {:.0}%", live.left_trigger * 100.0))
                .font_size(12.0),
            ProgressBar::new()
                .minimum(0.0)
                .maximum(100.0)
                .value((live.left_trigger * 100.0) as f64),
            TextBlock::new()
                .text(format!("Right Trigger (RT): {:.0}%", live.right_trigger * 100.0))
                .font_size(12.0),
            ProgressBar::new()
                .minimum(0.0)
                .maximum(100.0)
                .value((live.right_trigger * 100.0) as f64),
        )),
    );

    let caps_card = card(
        StackPanel::new().spacing(6.0).children((
            section_header(
                "Hardware & Feature Capability Matrix",
                "Accurate status of what is active in this build",
                c,
            ),
            cap_row("XInput Gamepads (Xbox 360 / One / Series / compatible)", "Active", c.success),
            cap_row("Button Chords & Windows Shortcut Combos", "Active", c.success),
            cap_row("Auto On-Screen Keyboard (UI Automation focus detection)", "Active", c.success),
            cap_row("Game Auto-Pause Guard (Steam / Epic / Custom EXE)", "Active", c.success),
            cap_row("Native WinUI 3 UI via windows-reactor (Mica + Theme)", "Active", c.success),
            cap_row("Dual Rumble / Vibration Testing (XInputSetState)", "Active", c.success),
            cap_row("Guide Button / DualSense Touchpad / Gyroscope", "Planned (Non-XInput)", c.muted_text),
            cap_row("Elevated (Admin) window injection", "Blocked by Windows UIPI", c.warning),
        )),
    );

    let mut all = vec![auto_card.into()];
    all.extend(dev_cards);
    all.push(trig_card.into());
    all.push(caps_card.into());
    StackPanel::new().spacing(10.0).children(all).into()
}

fn cap_row(label: &str, status: &str, color: Color) -> Grid {
    Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .children((
            TextBlock::new().text(label).font_size(12.0).grid_column(0),
            TextBlock::new()
                .text(status)
                .font_size(11.5)
                .font_weight(FontWeight::SEMI_BOLD)
                .foreground(color)
                .grid_column(1),
        ))
}

// =========================================================================
// GAMES & AUTO-PAUSE PAGE
// =========================================================================

pub fn build_games_page(
    app: &ApplicationState,
    snap: &LiveSnapshot,
    new_game_name: &str,
    new_game_exe: &str,
    detected_games: &[GameRule],
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> View {
    let rules = &app.settings.game_rules;
    let running = &snap.game_guard.running_exe_names;

    let status_banner = if !app.settings.auto_pause_for_games {
        InfoBar::new()
            .is_open(true)
            .is_closable(false)
            .severity(InfoBarSeverity::Informational)
            .title("Auto-Pause Disabled")
            .message("Toggle 'Auto-pause when a listed game is running' on to keep Flow Mapper from interfering with games.")
    } else if let Some(ref game_name) = snap.game_guard.active_game_name {
        InfoBar::new()
            .is_open(true)
            .is_closable(false)
            .severity(InfoBarSeverity::Warning)
            .title(format!("Game Running — {game_name}"))
            .message("Flow Mapper is automatically paused and all held synthetic keys were released. Mapping resumes when the game closes.")
    } else {
        InfoBar::new()
            .is_open(true)
            .is_closable(false)
            .severity(InfoBarSeverity::Success)
            .title("Monitoring Active")
            .message(format!(
                "Watching {} enabled game rule(s). Flow Mapper pauses automatically whenever one launches.",
                rules.iter().filter(|r| r.enabled).count()
            ))
    };

    let controls_card = card(
        StackPanel::new().spacing(12.0).children((
            setting_row(
                "Auto-pause when a listed game is running",
                "Releases held keys immediately and pauses mapping so native game controller input is never affected",
                ToggleSwitch::new()
                    .is_on(app.settings.auto_pause_for_games)
                    .on_toggled(ctx.callback(Message::SetAutoPauseForGames)),
                c,
            ),
            section_header(
                "Add Game or App",
                "Browse for a game executable, enter its process name (e.g. cs2.exe), or scan Steam & Epic libraries.",
                c,
            ),
            Grid::new()
                .columns([
                    GridLength::Star(1.2),
                    GridLength::Star(1.0),
                    GridLength::Auto,
                    GridLength::Auto,
                ])
                .column_spacing(8.0)
                .children((
                    TextBox::new()
                        .grid_column(0)
                        .placeholder_text("Game name (e.g. Elden Ring)")
                        .text(new_game_name)
                        .on_text_changed(ctx.callback(|s: Rc<str>| {
                            Message::SetNewGameName(s.to_string())
                        })),
                    TextBox::new()
                        .grid_column(1)
                        .placeholder_text("Process exe (e.g. eldenring.exe)")
                        .text(new_game_exe)
                        .on_text_changed(ctx.callback(|s: Rc<str>| {
                            Message::SetNewGameExe(s.to_string())
                        })),
                    Button::new()
                        .grid_column(2)
                        .content("+ Add")
                        .style(ButtonStyle::Accent)
                        .on_click(ctx.message(Message::AddGameManual)),
                    Button::new()
                        .grid_column(3)
                        .content("Browse .exe...")
                        .on_click(ctx.message(Message::BrowseGameExe)),
                )),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((Button::new()
                    .content("Scan Installed Games (Steam / Epic)")
                    .on_click(ctx.message(Message::ScanInstalledGames)),)),
        )),
    );

    let mut rule_rows: Vec<View> = Vec::new();
    for rule in rules {
        let is_running = running.contains(&rule.exe_name);
        let id_toggle = rule.id.clone();
        let id_remove = rule.id.clone();
        rule_rows.push(
            card_compact(
                Grid::new()
                    .columns([GridLength::Pixel(62.0), GridLength::STAR, GridLength::Auto])
                    .column_spacing(10.0)
                    .children((
                        ToggleSwitch::new()
                            .grid_column(0)
                            .is_on(rule.enabled)
                            .vertical_alignment(VerticalAlignment::Center)
                            .on_toggled(ctx.callback(move |on: bool| Message::ToggleGameRule {
                                id: id_toggle.clone(),
                                enabled: on,
                            })),
                        StackPanel::new()
                            .spacing(2.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .grid_column(1)
                            .children((
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(8.0)
                                    .children((
                                        TextBlock::new()
                                            .text(&rule.name)
                                            .font_size(13.0)
                                            .font_weight(FontWeight::SEMI_BOLD),
                                        if is_running {
                                            View::from(pill(
                                                "● RUNNING",
                                                c.warning_soft,
                                                c.warning,
                                                c.warning,
                                            ))
                                        } else {
                                            View::from(pill(
                                                "○ Idle",
                                                c.subtle_bg,
                                                c.muted_text,
                                                c.border,
                                            ))
                                        },
                                    )),
                                TextBlock::new()
                                    .text(format!("{}  ·  {}", rule.exe_name, rule.source))
                                    .font_family("Consolas")
                                    .font_size(11.0)
                                    .foreground(c.muted_text),
                            )),
                        Button::new()
                            .grid_column(2)
                            .content("Remove")
                            .vertical_alignment(VerticalAlignment::Center)
                            .on_click(ctx.message(Message::RemoveGameRule(id_remove))),
                    )),
            )
            .into(),
        );
    }

    if rule_rows.is_empty() {
        rule_rows.push(
            card(
                TextBlock::new()
                    .text("No games added yet. Click 'Browse .exe...', type a process name, or click 'Scan Installed Games'.")
                    .font_size(12.0)
                    .foreground(c.muted_text),
            )
            .into(),
        );
    }

    let mut sections: Vec<View> = vec![status_banner.into(), controls_card.into()];
    sections.push(
        section_header(
            format!("Watched Games ({})", rules.len()),
            "Flow Mapper pauses whenever any enabled game below is running",
            c,
        )
        .into(),
    );
    sections.extend(rule_rows);

    if !detected_games.is_empty() {
        let mut det_rows: Vec<View> = Vec::new();
        for g in detected_games {
            let already_added = rules.iter().any(|r| r.exe_name == g.exe_name);
            let game_clone = g.clone();
            det_rows.push(
                Border::new()
                    .background(c.subtle_bg)
                    .border_brush(c.border)
                    .border_thickness(1.0)
                    .corner_radius(6.0)
                    .padding(Thickness::xy(10.0, 6.0))
                    .content(
                        Grid::new()
                            .columns([GridLength::STAR, GridLength::Auto])
                            .children((
                                StackPanel::new().spacing(1.0).grid_column(0).children((
                                    TextBlock::new()
                                        .text(&g.name)
                                        .font_size(12.5)
                                        .font_weight(FontWeight::SEMI_BOLD),
                                    TextBlock::new()
                                        .text(format!("{}  ·  {}", g.exe_name, g.source))
                                        .font_family("Consolas")
                                        .font_size(10.5)
                                        .foreground(c.muted_text),
                                )),
                                Button::new()
                                    .grid_column(1)
                                    .content(if already_added { "Added" } else { "+ Add" })
                                    .is_enabled(!already_added)
                                    .on_click(ctx.message(Message::AddDetectedGame(game_clone))),
                            )),
                    )
                    .into(),
            );
        }
        sections.push(
            card(
                StackPanel::new().spacing(8.0).children((
                    section_header(
                        format!("Detected Installed Games ({})", detected_games.len()),
                        "Click '+ Add' to add any game to your auto-pause list",
                        c,
                    ),
                    StackPanel::new().spacing(5.0).children(det_rows),
                )),
            )
            .into(),
        );
    }

    StackPanel::new().spacing(10.0).children(sections).into()
}

// =========================================================================
// SETTINGS PAGE
// =========================================================================

pub fn build_settings_page(
    app: &ApplicationState,
    snap: &LiveSnapshot,
    run_at_startup: bool,
    update_status: &UpdateStatus,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> View {
    let s = &app.settings;
    let theme_items: Vec<&str> = ThemeMode::ALL.iter().map(|t| t.display_name()).collect();
    let poll_items: Vec<&str> = AppSettings::POLLING_OPTIONS
        .iter()
        .map(|hz| match hz {
            60 => "60 Hz",
            125 => "125 Hz",
            250 => "250 Hz",
            500 => "500 Hz",
            _ => "250 Hz",
        })
        .collect();
    let osk_items: Vec<&str> = OskKeyboardKind::ALL
        .iter()
        .map(|k| k.display_name())
        .collect();

    let osk_card = card(
        StackPanel::new().spacing(12.0).children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .children((
                    section_header(
                        "On-Screen Keyboard (Auto-Typing)",
                        "Controller-navigable keyboard: D-Pad selects keys, A types, B backspaces, LT is Shift, Y is Enter, and LT + Y dismisses.",
                        c,
                    )
                    .grid_column(0),
                    Button::new()
                        .grid_column(1)
                        .content("Test Open Keyboard")
                        .style(ButtonStyle::Accent)
                        .on_click(ctx.message(Message::ToggleOsk)),
                )),
            setting_row(
                "Auto-open keyboard when typing is needed",
                "Uses Windows UI Automation to detect text boxes, search bars, and browser inputs",
                ToggleSwitch::new()
                    .is_on(s.auto_osk_enabled)
                    .on_toggled(ctx.callback(Message::SetAutoOskEnabled)),
                c,
            ),
            setting_row(
                "Keyboard Type",
                "Flow Mapper Controller Keyboard never steals focus and supports D-Pad + A/B/LT/Y typing everywhere",
                ComboBox::new()
                    .width(295.0)
                    .items_source(osk_items)
                    .selected_index(s.osk_kind.to_u8() as usize)
                    .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                        Message::SetOskKind(OskKeyboardKind::from_u8(idx.unwrap_or(0) as u8))
                    })),
                c,
            ),
            setting_row(
                "Auto-hide keyboard when leaving a text field",
                "Closes the keyboard automatically once focus moves to a non-text element",
                ToggleSwitch::new()
                    .is_on(s.auto_osk_hide_on_blur)
                    .on_toggled(ctx.callback(Message::SetAutoOskHideOnBlur)),
                c,
            ),
            setting_row(
                "Ignore Flow Mapper's own text boxes",
                "Keep keyboard closed when typing profile names or game entries inside this window",
                ToggleSwitch::new()
                    .is_on(s.osk_ignore_self)
                    .on_toggled(ctx.callback(Message::SetOskIgnoreSelf)),
                c,
            ),
            TextBlock::new()
                .text(format!("Live Monitor: {}", snap.osk.last_event))
                .font_size(11.5)
                .foreground(c.muted_text),
        )),
    );

    let app_card = card(
        StackPanel::new().spacing(12.0).children((
            section_header("Appearance & Engine", "Native WinUI 3 window chrome and polling behavior", c),
            setting_row(
                "Theme",
                "Match Windows system preference, or force Light / Dark mode",
                ComboBox::new()
                    .width(180.0)
                    .items_source(theme_items)
                    .selected_index(s.theme.to_index())
                    .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                        Message::SetTheme(ThemeMode::from_index(idx.unwrap_or(0)))
                    })),
                c,
            ),
            setting_row(
                "Controller Polling Rate",
                "Higher rates give smoother pointer response with slightly more CPU usage",
                ComboBox::new()
                    .width(140.0)
                    .items_source(poll_items)
                    .selected_index(s.polling_index())
                    .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                        Message::SetPollingIndex(idx.unwrap_or(2))
                    })),
                c,
            ),
            setting_row(
                "Run Flow Mapper at Windows startup",
                "Automatically launch Flow Mapper minimized to the system tray when you sign in to Windows (HKCU Run key)",
                ToggleSwitch::new()
                    .is_on(run_at_startup)
                    .on_toggled(ctx.callback(Message::SetRunAtStartup)),
                c,
            ),
            setting_row(
                "Minimize to tray when closed",
                "Keep Flow Mapper running in the system tray when closing the window instead of exiting",
                ToggleSwitch::new()
                    .is_on(s.minimize_to_tray_on_close)
                    .on_toggled(ctx.callback(Message::SetMinimizeToTrayOnClose)),
                c,
            ),
            setting_row(
                "Start Paused",
                "Launch Flow Mapper with input injection paused until you resume manually or via combo",
                ToggleSwitch::new()
                    .is_on(s.start_paused)
                    .on_toggled(ctx.callback(Message::SetStartPaused)),
                c,
            ),
            setting_row(
                "Confirm Before Clearing Mappings",
                "Prompt for confirmation before wiping button bindings",
                ToggleSwitch::new()
                    .is_on(s.confirm_clear)
                    .on_toggled(ctx.callback(Message::SetConfirmClear)),
                c,
            ),
            setting_row(
                "Verbose Diagnostics Logging",
                "Emit debug logs (takes full effect on next launch)",
                ToggleSwitch::new()
                    .is_on(s.log_verbose)
                    .on_toggled(ctx.callback(Message::SetLogVerbose)),
                c,
            ),
        )),
    );

    let updates_card = build_updates_card(app, update_status, true, c, ctx);

    let storage_card = card_compact(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                section_header(
                    "Configuration Storage",
                    format!("AppData folder: {}", config_dir().display()),
                    c,
                )
                .grid_column(0),
                Button::new()
                    .grid_column(1)
                    .content("Open Folder")
                    .on_click(ctx.message(Message::OpenConfigFolder)),
            )),
    );

    StackPanel::new()
        .spacing(12.0)
        .children((osk_card, updates_card, app_card, storage_card))
        .into()
}

// =========================================================================
// UPDATES CARD (SHARED BY SETTINGS & ABOUT)
// =========================================================================

pub fn build_updates_card(
    app: &ApplicationState,
    status: &UpdateStatus,
    show_startup_toggle: bool,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> Border {
    let checking = matches!(status, UpdateStatus::Checking);

    let (badge_text, badge_bg, badge_fg, detail_text) = match status {
        UpdateStatus::Idle => (
            format!("v{APP_VERSION}"),
            c.subtle_bg,
            c.muted_text,
            "Check GitHub Releases (adityasriv2317/FlowMapper) for a newer installer.".to_string(),
        ),
        UpdateStatus::Checking => (
            "Checking...".to_string(),
            c.accent_soft,
            c.accent,
            "Contacting GitHub Releases API...".to_string(),
        ),
        UpdateStatus::UpToDate { latest_version, .. } => (
            "Up to Date".to_string(),
            c.success_soft,
            c.success,
            format!("You are running the latest version (v{APP_VERSION}; latest release: v{latest_version})."),
        ),
        UpdateStatus::UpdateAvailable(info) => (
            format!("Update v{}", info.version),
            c.warning_soft,
            c.warning,
            format!(
                "New release available: {} ({}){}",
                info.title,
                if info.published_at.is_empty() {
                    "latest"
                } else {
                    info.published_at.as_str()
                },
                if info.notes_preview.is_empty() {
                    String::new()
                } else {
                    format!(" — {}", info.notes_preview)
                }
            ),
        ),
        UpdateStatus::NoReleasesYet => (
            "No Releases".to_string(),
            c.subtle_bg,
            c.muted_text,
            format!("You are on v{APP_VERSION}. No published GitHub releases were found yet."),
        ),
        UpdateStatus::Error(err) => (
            "Check Failed".to_string(),
            c.warning_soft,
            c.warning,
            err.clone(),
        ),
    };

    let mut actions: Vec<View> = vec![Button::new()
        .content(if checking {
            "Checking..."
        } else {
            "Check for Updates"
        })
        .is_enabled(!checking)
        .style(ButtonStyle::Accent)
        .on_click(ctx.message(Message::CheckForUpdates))
        .into()];

    match status {
        UpdateStatus::UpdateAvailable(info) => {
            if let Some(ref dl) = info.download_url {
                actions.push(
                    Button::new()
                        .content("Download Installer")
                        .style(ButtonStyle::Accent)
                        .on_click(ctx.message(Message::OpenUrl(dl.clone())))
                        .into(),
                );
            }
            actions.push(
                Button::new()
                    .content("Release Notes")
                    .on_click(ctx.message(Message::OpenUrl(info.html_url.clone())))
                    .into(),
            );
        }
        UpdateStatus::UpToDate { release_url, .. } => {
            actions.push(
                Button::new()
                    .content("View Release")
                    .on_click(ctx.message(Message::OpenUrl(release_url.clone())))
                    .into(),
            );
        }
        _ => {
            actions.push(
                Button::new()
                    .content("Open Releases Page")
                    .on_click(ctx.message(Message::OpenUrl(GITHUB_RELEASES_URL.to_string())))
                    .into(),
            );
        }
    }

    let mut body: Vec<View> = vec![
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(10.0)
            .children((
                section_header(
                    "Updates",
                    format!("Current version: v{APP_VERSION}  ·  Source: github.com/adityasriv2317/FlowMapper"),
                    c,
                )
                .grid_column(0),
                pill(badge_text, badge_bg, badge_fg, badge_fg).grid_column(1),
            ))
            .into(),
        TextBlock::new()
            .text(detail_text)
            .font_size(12.0)
            .foreground(c.muted_text)
            .text_wrapping(TextWrapping::Wrap)
            .into(),
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(actions)
            .into(),
    ];

    if show_startup_toggle {
        body.push(
            setting_row(
                "Check for updates automatically on launch",
                "Checks GitHub Releases quietly in the background when Flow Mapper opens",
                ToggleSwitch::new()
                    .is_on(app.settings.auto_check_updates)
                    .on_toggled(ctx.callback(Message::SetAutoCheckUpdates)),
                c,
            )
            .into(),
        );
    }

    card(StackPanel::new().spacing(10.0).children(body))
}

// =========================================================================
// ABOUT PAGE
// =========================================================================

pub fn build_about_page(
    app: &ApplicationState,
    update_status: &UpdateStatus,
    c: UiColors,
    ctx: &mut ViewContext<FlowMapperApp>,
) -> View {
    let hero_card = card(
        Grid::new()
            .columns([GridLength::Auto, GridLength::STAR])
            .column_spacing(16.0)
            .children((
                Border::new()
                    .width(56.0)
                    .height(56.0)
                    .corner_radius(12.0)
                    .background(c.subtle_bg)
                    .border_brush(c.border)
                    .border_thickness(1.0)
                    .padding(6.0)
                    .grid_column(0)
                    .vertical_alignment(VerticalAlignment::Center)
                    .content(
                        Image::new()
                            .source_data(EncodedImage::from_static(crate::ui::palette::APP_ICON_PNG))
                            .width(44.0)
                            .height(44.0),
                    ),
                StackPanel::new()
                    .spacing(4.0)
                    .vertical_alignment(VerticalAlignment::Center)
                    .grid_column(1)
                    .children((
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(10.0)
                            .children((
                                TextBlock::new()
                                    .text("Flow Mapper")
                                    .font_size(20.0)
                                    .font_weight(FontWeight::BOLD),
                                pill(
                                    format!("v{APP_VERSION}"),
                                    c.accent_soft,
                                    c.accent,
                                    c.accent,
                                ),
                            )),
                        TextBlock::new()
                            .text("Native Windows 11 WinUI 3 controller-to-mouse/keyboard mapper with a controller-navigable On-Screen Keyboard, shortcut chords, game auto-pause, and GitHub update checking.")
                            .font_size(12.5)
                            .foreground(c.muted_text)
                            .text_wrapping(TextWrapping::Wrap),
                    )),
            )),
    );

    let updates_card = build_updates_card(app, update_status, true, c, ctx);

    let links_card = card(
        StackPanel::new().spacing(10.0).children((
            section_header(
                "GitHub & Links",
                "Source code, latest installer releases, and issue tracking",
                c,
            ),
            link_row(
                "GitHub Repository",
                GITHUB_REPO_URL,
                "Open Repo",
                c,
                ctx.message(Message::OpenUrl(GITHUB_REPO_URL.to_string())),
            ),
            link_row(
                "Releases & Downloads",
                GITHUB_RELEASES_URL,
                "View Releases",
                c,
                ctx.message(Message::OpenUrl(GITHUB_RELEASES_URL.to_string())),
            ),
            link_row(
                "Report a Bug or Request a Feature",
                GITHUB_ISSUES_URL,
                "Open Issues",
                c,
                ctx.message(Message::OpenUrl(GITHUB_ISSUES_URL.to_string())),
            ),
        )),
    );

    let kb_ref_card = card(
        StackPanel::new().spacing(8.0).children((
            section_header(
                "Controller Keyboard Shortcuts",
                "Active automatically whenever the On-Screen Keyboard is open",
                c,
            ),
            cap_row("D-Pad Up / Down / Left / Right", "Navigate & select keyboard buttons", c.accent),
            cap_row("A Button", "Type / press selected button", c.accent),
            cap_row("B Button", "Backspace (hold to repeat)", c.accent),
            cap_row("LT (Left Trigger)", "Hold for Shift (uppercase & symbols)", c.accent),
            cap_row("Y Button", "Enter", c.accent),
            cap_row("LT + Y", "Dismiss keyboard", c.warning),
            cap_row("Back + Y", "Toggle keyboard on / off", c.success),
        )),
    );

    StackPanel::new()
        .spacing(12.0)
        .children((hero_card, updates_card, links_card, kb_ref_card))
        .into()
}

fn link_row(
    title: &str,
    url: &str,
    btn_label: &str,
    c: UiColors,
    on_click: Callback<()>,
) -> Border {
    Border::new()
        .background(c.subtle_bg)
        .border_brush(c.border)
        .border_thickness(1.0)
        .corner_radius(6.0)
        .padding(Thickness::xy(12.0, 8.0))
        .content(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(12.0)
                .children((
                    StackPanel::new()
                        .spacing(1.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .grid_column(0)
                        .children((
                            TextBlock::new()
                                .text(title)
                                .font_size(12.5)
                                .font_weight(FontWeight::SEMI_BOLD),
                            TextBlock::new()
                                .text(url)
                                .font_family("Consolas")
                                .font_size(11.0)
                                .foreground(c.accent),
                        )),
                    Button::new()
                        .grid_column(1)
                        .content(btn_label)
                        .on_click(on_click),
                )),
        )
}

fn setting_row(title: &str, description: &str, control: impl Into<View>, c: UiColors) -> Border {
    Border::new()
        .background(c.subtle_bg)
        .border_brush(c.border)
        .border_thickness(1.0)
        .corner_radius(6.0)
        .padding(Thickness::xy(12.0, 8.0))
        .content(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(12.0)
                .children((
                    StackPanel::new()
                        .spacing(1.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .grid_column(0)
                        .children((
                            TextBlock::new()
                                .text(title)
                                .font_size(12.5)
                                .font_weight(FontWeight::SEMI_BOLD),
                            TextBlock::new()
                                .text(description)
                                .font_size(11.0)
                                .foreground(c.muted_text)
                                .text_wrapping(TextWrapping::Wrap),
                        )),
                    Border::new()
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(control),
                )),
        )
}
