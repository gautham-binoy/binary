mod config;
mod desktop_apps;
mod protocol;
mod screen;
mod service;
mod telemetry;
mod ui;
mod usb_aoa;
mod wifi_server;

use config::load_config;
use service::BinaryService;
use std::sync::Arc;
use tracing::info;
use ui::BinaryHostApp;

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt().init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let headless = args.iter().any(|a| a == "--headless" || a == "--daemon");
    let minimized = args.iter().any(|a| a == "--minimized");

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Binary Linux Host\n\
             Usage: binary-linux [OPTIONS]\n\
               --headless, --daemon   Run service without opening GUI window\n\
               --minimized            Start GUI minimized to tray\n\
               -h, --help             Show help"
        );
        return Ok(());
    }

    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed creating Tokio runtime"),
    );

    let cfg = load_config();
    let service = BinaryService::new(cfg.clone());

    if cfg.service_enabled_on_start || headless {
        rt.block_on(service.start());
    }

    if headless {
        info!("Running Binary Linux Host in headless daemon mode (Ctrl+C to stop)");
        rt.block_on(async {
            let _ = tokio::signal::ctrl_c().await;
            service.stop().await;
        });
        return Ok(());
    }

    let native_options = eframe::NativeOptions {
        vsync: false,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([980.0, 680.0])
            .with_min_inner_size([760.0, 520.0])
            .with_visible(!minimized),
        ..Default::default()
    };

    let rt_ui = rt.clone();
    let svc_ui = service.clone();
    eframe::run_native(
        "Binary Host",
        native_options,
        Box::new(move |_cc| Ok(Box::new(BinaryHostApp::new(rt_ui, svc_ui, cfg, minimized)))),
    )
}
