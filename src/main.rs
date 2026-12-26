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

use windows_reactor::{App, WindowPolicy};

use crate::ui::FlowMapperApp;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let policy = WindowPolicy::new()
        .title("Flow Mapper")
        .client_size(1280.0, 860.0)
        .minimum_client_size(960.0, 640.0);

    App::run_component_with_policy::<FlowMapperApp>((), policy)?;
    Ok(())
}
