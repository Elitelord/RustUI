// Minimal static egui window: a single label, reactive mode (no request_repaint),
// so egui only repaints on input. Idle CPU here is eframe/winit/glow's own cost
// with nothing driving a frame. Compare against repros/slint-idle.
use eframe::egui;

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([360.0, 220.0]),
        ..Default::default()
    };
    eframe::run_ui_native("egui idle", opts, |ui, _frame| {
        ui.label("idle");
    })
}
