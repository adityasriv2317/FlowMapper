use tracing_subscriber::EnvFilter;

/// Initialize structured diagnostics without logging any sensitive user data.
pub fn init_tracing(verbose: bool) {
    let default_level = if verbose {
        "info,flow_mapper=debug"
    } else {
        "warn,flow_mapper=info"
    };
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}
