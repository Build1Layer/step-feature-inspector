#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]).with_title("STEP查看及特征提取器"),
        ..Default::default()
    };
    eframe::run_native("STEP查看及特征提取器", options, Box::new(|cc| Ok(Box::new(inspector_view::create_app(cc)))))
}
