mod app;
mod printer;
mod render;

use app::App;
use eframe::egui;

fn main() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ppX6Edit")
            .with_inner_size([1280.0, 780.0])
            .with_position([60.0, 30.0])
            .with_min_inner_size([980.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ppX6Edit",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
    .expect("failed to start ppX6Edit");
}
