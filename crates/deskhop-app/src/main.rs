//! deskhop-app: the window that shows the screens (layout editor, step U1).
//!
//! For now it only draws this machine's monitors, scaled to fit the window.

use deskhop_core::Monitor;
use deskhop_core::layout::bounds;
use deskhop_platform::list_monitors;
use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "deskhop",
        options,
        Box::new(|_creation_context| Ok(Box::new(DeskhopApp::new()))),
    )
}

struct DeskhopApp {
    local_monitors: Vec<Monitor>,
}

impl DeskhopApp {
    fn new() -> DeskhopApp {
        DeskhopApp {
            local_monitors: list_monitors(),
        }
    }
}

impl eframe::App for DeskhopApp {
    /// Called for every frame: describe what the window should look like right now.
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(root_ui, |ui| {
            ui.heading("Screens");

            // Take all the remaining space as a canvas to draw on.
            let (response, painter) =
                ui.allocate_painter(ui.available_size(), egui::Sense::hover());
            let canvas = response.rect;

            let Some(world) = bounds(&self.local_monitors) else {
                ui.label("No monitors found.");
                return;
            };

            // Scale so that every monitor fits, leaving a margin around them.
            let scale = 0.8
                * (canvas.width() / world.width() as f32)
                    .min(canvas.height() / world.height() as f32);

            // Center the whole drawing in the canvas.
            let drawing_size = egui::vec2(world.width() as f32, world.height() as f32) * scale;
            let origin = canvas.center() - drawing_size / 2.0;

            for (index, monitor) in self.local_monitors.iter().enumerate() {
                // From real pixels (virtual desktop) to points on the canvas.
                let top_left = origin
                    + egui::vec2(
                        (monitor.x - world.left) as f32,
                        (monitor.y - world.top) as f32,
                    ) * scale;
                let size = egui::vec2(monitor.width as f32, monitor.height as f32) * scale;
                let rect = egui::Rect::from_min_size(top_left, size);

                painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(60, 60, 70));
                painter.rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(140, 140, 160)),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{}\n{} x {}", index + 1, monitor.width, monitor.height),
                    egui::FontId::proportional(18.0),
                    egui::Color32::WHITE,
                );
            }
        });
    }
}
