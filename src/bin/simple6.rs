
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Serialize, Deserialize)]
struct StrokeLine {
    /// Stored as [x, y] pairs relative to the top-left of the canvas
    points: Vec<[f32; 2]>,
    color: [u8; 4],
    width: f32,
}

#[derive(Serialize, Deserialize)]
struct ProjectData {
    canvas_size: [f32; 2],
    lines: Vec<StrokeLine>,
    notes: String,
}

struct DrawingApp {
    lines: Vec<StrokeLine>,
    current_color: Color32,
    brush_width: f32,
    canvas_size: Vec2,
    notes: String,
    current_file: Option<PathBuf>,
    show_toolbar: bool,
    show_editor: bool,
    dark_mode: bool,
}

impl Default for DrawingApp {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            current_color: Color32::BLACK,
            brush_width: 3.0,
            canvas_size: Vec2::new(1600.0, 1200.0),
            notes: String::from("Write your notes here..."),
            current_file: None,
            show_toolbar: true,
            show_editor: true,
            dark_mode: true,
        }
    }
}

impl DrawingApp {
    fn new_project(&mut self) {
        self.lines.clear();
        self.notes.clear();
        self.current_file = None;
    }

    fn open_project(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Paint & Notes Project", &["json"])
            .add_filter("Text / Markdown", &["txt", "md"])
            .pick_file()
        {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(project) = serde_json::from_str::<ProjectData>(&content) {
                    self.canvas_size = Vec2::new(project.canvas_size[0], project.canvas_size[1]);
                    self.lines = project.lines;
                    self.notes = project.notes;
                    self.current_file = Some(path);
                } else {
                    // Fallback: load plain text/markdown directly into the editor
                    self.notes = content;
                    self.current_file = None;
                }
            }
        }
    }

    fn save_to_path(&mut self, path: PathBuf) {
        let project = ProjectData {
            canvas_size: [self.canvas_size.x, self.canvas_size.y],
            lines: self.lines.clone(),
            notes: self.notes.clone(),
        };

        if let Ok(json) = serde_json::to_string_pretty(&project) {
            if fs::write(&path, json).is_ok() {
                self.current_file = Some(path);
            }
        }
    }

    fn save_project(&mut self) {
        if let Some(path) = self.current_file.clone() {
            self.save_to_path(path);
        } else {
            self.save_project_as();
        }
    }

    fn save_project_as(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("drawing.json")
            .add_filter("Paint & Notes Project", &["json"])
            .save_file()
        {
            self.save_to_path(path);
        }
    }

    fn export_image(&self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("canvas.bmp")
            .add_filter("Bitmap Image", &["bmp"])
            .save_file()
        {
            let _ = export_canvas_bmp(&path, self.canvas_size, &self.lines);
        }
    }
}

impl eframe::App for DrawingApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.dark_mode {
            ui.ctx().set_visuals(egui::Visuals::dark());
        } else {
            ui.ctx().set_visuals(egui::Visuals::light());
        }

        // TOP MENU BAR
        egui::Panel::top("menu_bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New").clicked() {
                        self.new_project();
                        ui.close();
                    }
                    if ui.button("Open...").clicked() {
                        self.open_project();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Save").clicked() {
                        self.save_project();
                        ui.close();
                    }
                    if ui.button("Save As...").clicked() {
                        self.save_project_as();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Export Canvas (.bmp)...").clicked() {
                        self.export_image();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Quit").clicked() {
                        ui.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button("View", |ui| {
                    if ui
                        .checkbox(&mut self.show_toolbar, "Show Toolbar")
                        .clicked()
                    {
                        ui.close();
                    }
                    if ui
                        .checkbox(&mut self.show_editor, "Show Text Editor")
                        .clicked()
                    {
                        ui.close();
                    }
                    ui.separator();
                    if ui.checkbox(&mut self.dark_mode, "Dark Theme").clicked() {
                        ui.close();
                    }
                });

                // Show active project filename on the right side of the menu bar
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = self
                        .current_file
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())
                        .unwrap_or("Untitled");
                    ui.weak(label);
                });
            });
        });

        // LEFT TOOLBAR
        if self.show_toolbar {
            egui::Panel::left("toolbar")
                .resizable(false)
                .default_size(140.0)
                .show(ui, |ui| {
                    ui.add_space(6.0);
                    ui.heading("Tools");
                    ui.separator();

                    ui.label("Color:");
                    ui.color_edit_button_srgba(&mut self.current_color);

                    ui.add_space(6.0);
                    ui.label("Brush Size:");
                    ui.add(egui::Slider::new(&mut self.brush_width, 1.0..=30.0));

                    ui.separator();
                    ui.label("Canvas Size:");
                    ui.add(
                        egui::DragValue::new(&mut self.canvas_size.x)
                            .range(200.0..=4000.0)
                            .speed(10.0)
                            .prefix("W: "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut self.canvas_size.y)
                            .range(200.0..=4000.0)
                            .speed(10.0)
                            .prefix("H: "),
                    );

                    ui.separator();
                    if ui.button("Undo").clicked() {
                        self.lines.pop();
                    }
                    if ui.button("Clear Canvas").clicked() {
                        self.lines.clear();
                    }
                    if ui.button("Clear Text").clicked() {
                        self.notes.clear();
                    }
                });
        }

        // RIGHT RESIZABLE TEXT EDITOR
        if self.show_editor {
            egui::Panel::right("editor_panel")
                .resizable(true)
                .default_size(430.0)
                .min_size(150.0)
                .show(ui, |ui| {
                    let editor_size = ui.available_size();

                    egui::ScrollArea::vertical()
                        .id_salt("editor_scroll")
                        .show(ui, |ui| {
                            ui.add_sized(
                                editor_size,
                                egui::TextEdit::multiline(&mut self.notes)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                });
        }

        // CENTER SCROLLABLE CANVAS
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both()
                .id_salt("canvas_scroll")
                .show(ui, |ui| {
                    let (response, painter) = ui.allocate_painter(self.canvas_size, Sense::drag());

                    let canvas_origin = response.rect.min;

                    painter.rect_filled(response.rect, 0.0, Color32::WHITE);
                    painter.rect_stroke(
                        response.rect,
                        0.0,
                        Stroke::new(1.0, Color32::DARK_GRAY),
                        egui::StrokeKind::Inside,
                    );

                    if response.drag_started() {
                        self.lines.push(StrokeLine {
                            points: Vec::new(),
                            color: self.current_color.to_array(),
                            width: self.brush_width,
                        });
                    }

                    if let Some(pointer_pos) = response.interact_pointer_pos() {
                        if response.dragged() {
                            if let Some(current_line) = self.lines.last_mut() {
                                let local_pos = pointer_pos - canvas_origin;
                                current_line.points.push([local_pos.x, local_pos.y]);
                            }
                        }
                    }

                    for line in &self.lines {
                        let color = Color32::from_rgba_unmultiplied(
                            line.color[0],
                            line.color[1],
                            line.color[2],
                            line.color[3],
                        );
                        if line.points.len() >= 2 {
                            let screen_points: Vec<Pos2> = line
                                .points
                                .iter()
                                .map(|&[x, y]| canvas_origin + Vec2::new(x, y))
                                .collect();
                            painter.add(egui::Shape::line(
                                screen_points,
                                Stroke::new(line.width, color),
                            ));
                        } else if let Some(&[x, y]) = line.points.first() {
                            painter.circle_filled(
                                canvas_origin + Vec2::new(x, y),
                                line.width / 2.0,
                                color,
                            );
                        }
                    }
                });
        });
    }
}
/// Rasterizes the full offscreen canvas to a 24-bit BMP image without extra dependencies
fn export_canvas_bmp(
    path: &PathBuf,
    canvas_size: Vec2,
    lines: &[StrokeLine],
) -> std::io::Result<()> {
    let width = canvas_size.x.max(1.0) as usize;
    let height = canvas_size.y.max(1.0) as usize;
    // White RGB buffer
    let mut pixels = vec![255u8; width * height * 3];
    let mut draw_disc = |cx: f32, cy: f32, radius: f32, color: [u8; 4]| {
        let r_ceil = radius.ceil() as isize;
        let r_sq = radius * radius;
        let min_x = (cx.floor() as isize - r_ceil).max(0) as usize;
        let max_x = (cx.ceil() as isize + r_ceil).min(width as isize - 1) as usize;
        let min_y = (cy.floor() as isize - r_ceil).max(0) as usize;
        let max_y = (cy.ceil() as isize + r_ceil).min(height as isize - 1) as usize;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                if dx * dx + dy * dy <= r_sq {
                    let idx = (y * width + x) * 3;
                    pixels[idx] = color[0];
                    pixels[idx + 1] = color[1];
                    pixels[idx + 2] = color[2];
                }
            }
        }
    };
    for line in lines {
        let radius = (line.width * 0.5).max(0.5);
        if line.points.len() == 1 {
            let [x, y] = line.points[0];
            draw_disc(x, y, radius, line.color);
        } else {
            for window in line.points.windows(2) {
                let [x0, y0] = window[0];
                let [x1, y1] = window[1];
                let dist = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
                let steps = (dist / (radius * 0.35).max(0.5)).ceil() as usize;
                for i in 0..=steps {
                    let t = if steps == 0 {
                        0.0
                    } else {
                        i as f32 / steps as f32
                    };
                    draw_disc(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, radius, line.color);
                }
            }
        }
    }
    // Write 24-bit BMP file (rows stored bottom-to-top, padded to 4-byte multiples)
    let row_stride = (width * 3 + 3) & !3;
    let image_size = (row_stride * height) as u32;
    let file_size = 54 + image_size;
    let mut bmp = Vec::with_capacity(file_size as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&54u32.to_le_bytes());
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&(width as i32).to_le_bytes());
    bmp.extend_from_slice(&(height as i32).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&24u16.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&0_usize.to_le_bytes());
    bmp.extend_from_slice(&2835u32.to_le_bytes());
    bmp.extend_from_slice(&2835u32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    let padding = vec![0u8; row_stride - width * 3];
    for y in (0..height).rev() {
        for x in 0..width {
            let idx = (y * width + x) * 3;
            // BMP stores pixels in BGR order
            bmp.push(pixels[idx + 2]);
            bmp.push(pixels[idx + 1]);
            bmp.push(pixels[idx]);
        }
        bmp.extend_from_slice(&padding);
    }
    fs::write(path, bmp)
}
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(Vec2::new(1000.0, 600.0)),
        ..Default::default()
    };
    eframe::run_native(
        "Rust Paint & Notes",
        options,
        Box::new(|_cc| Ok(Box::new(DrawingApp::default()))),
    )
}
