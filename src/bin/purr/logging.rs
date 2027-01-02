//! Diagnostics: log lines, or a trace file in `profile` builds.

/// Write spans to `purr-trace.json` until the returned guard is dropped.
#[cfg(feature = "profile")]
#[must_use]
pub fn init() -> tracing_chrome::FlushGuard {
    use tracing_subscriber::prelude::*;

    let (chrome_layer, guard) = tracing_chrome::ChromeLayerBuilder::new()
        .file("purr-trace.json")
        .include_args(true)
        .build();
    tracing_subscriber::registry().with(chrome_layer).init();
    guard
}

/// Log everything when `verbose`, else what `RUST_LOG` asks for. Logs share
/// stdout with the report, so only errors show unless asked.
#[cfg(not(feature = "profile"))]
pub fn init(verbose: bool) {
    use tracing::Level;
    use tracing_subscriber::{filter::Targets, prelude::*};

    if verbose {
        tracing_subscriber::fmt()
            .with_max_level(Level::TRACE)
            .init();
        return;
    }
    let errors_only = || Targets::new().with_default(Level::ERROR);
    let filter = match std::env::var("RUST_LOG") {
        Ok(spec) if !spec.is_empty() => spec.parse().unwrap_or_else(|e| {
            eprintln!("Ignoring RUST_LOG={spec:?}: {e}");
            errors_only()
        }),
        _ => errors_only(),
    };
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(filter)
        .init();
}
