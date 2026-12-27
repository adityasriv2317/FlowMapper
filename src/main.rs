#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod configuration;
mod controller;
mod diagnostics;
mod game_guard;
mod input_output;
mod mapping;
mod osk;
mod services;
mod startup;
mod ui;
mod updater;

use windows_reactor::App;

use crate::ui::{FlowMapperLaunchInput, FlowMapperShell};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start_minimized = startup::should_start_minimized(std::env::args().skip(1));
    App::run_application::<FlowMapperShell>(FlowMapperLaunchInput { start_minimized })?;
    Ok(())
}
