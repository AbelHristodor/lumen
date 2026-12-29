//! Lumen desktop app. One Iced daemon with an operator window and a
//! projector window. Logic lives in `sda-core`, drawing in `sda-render`.

pub mod app;
pub mod displays;
pub mod msg;
pub mod shortcuts;
pub mod share;
pub mod state;
pub mod ui_theme;
pub mod view;
pub mod widgets;
pub mod workers;

pub use app::App;
pub use msg::{Msg, Tab};

/// Start persistent rotating logging, register fonts, and run the daemon.
pub fn run() -> iced::Result {
    let log_dir = sda_core::library::log_dir()
        .unwrap_or_else(|| std::env::temp_dir().join("lumen").join("logs"));
    // The leading `warn` is the level for every other crate. Without it
    // flexi_logger drops wgpu and iced errors.
    let log_filter = "warn,sda_app=info,sda_core=info,sda_render=info";

    let logger = flexi_logger::Logger::try_with_env_or_str(log_filter)
        .expect("valid default log filter")
        .log_to_file(
            flexi_logger::FileSpec::default()
                .directory(&log_dir)
                .basename("lumen")
                .suffix("log"),
        )
        .rotate(
            flexi_logger::Criterion::Size(5 * 1024 * 1024),
            flexi_logger::Naming::Timestamps,
            flexi_logger::Cleanup::KeepLogFiles(5),
        )
        // Without append every launch rotates the file. Five relaunches
        // would then delete a crash record.
        .append()
        .format_for_files(flexi_logger::detailed_format)
        .duplicate_to_stderr(flexi_logger::Duplicate::All);

    // Keep the handle alive until the daemon exits; dropping it shuts down
    // flexi_logger's file writer and flushes its buffers.
    let _logger_handle = match logger.start() {
        Ok(handle) => Some(handle),
        Err(error) => {
            eprintln!(
                "Could not start persistent Lumen logging in {}: {error}",
                log_dir.display()
            );
            env_logger::Builder::from_env(
                env_logger::Env::default().default_filter_or(log_filter),
            )
            .try_init()
            .ok();
            None
        }
    };

    std::panic::set_hook(Box::new(|info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        log::error!("Application panic: {info}\nBacktrace:\n{backtrace}");
    }));
    log::info!("Starting Lumen {}", env!("CARGO_PKG_VERSION"));
    let mut daemon = iced::daemon(App::boot, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(App::theme)
        .default_font(iced::Font::with_name("Inter"));
    for (_, bytes) in sda_render::fonts() {
        daemon = daemon.font(*bytes);
    }
    daemon = daemon.font(widgets::icon::BYTES);
    daemon.run()
}
