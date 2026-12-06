use rfd::FileDialog;
use std::{fs, path::PathBuf};

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([950.0, 650.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Bob-editor",
        options,
        Box::new(|_cc| Ok(Box::new(DrawingApp::default()))),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Curve,
    Rectangle,
    Circle,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragTarget {
    Move,
    Handle(usize),
}

#[derive(Clone)]
enum DrawItem {
    Curve {
        points: Vec<Pos2>,
        color: Color32,
        width: f32,
    },
    Rectangle {
        start: Pos2,
        end: Pos2,
        color: Color32,
        width: f32,
        filled: bool,
    },
    Circle {
        center: Pos2,
        radius: f32,
        color: Color32,
        width: f32,
        filled: bool,
    },
}

/// Evaluates a smooth Catmull-Rom spline passing through all `points`.
fn sample_catmull_rom(points: &[Pos2], subdivisions: usize) -> Vec<Pos2> {
    if points.len() < 2 {
        return points.to_vec();
    }
    if points.len() == 2 {
        return vec![points[0], points[1]];
    }

    let mut result = Vec::with_capacity((points.len() - 1) * subdivisions + 1);

    for i in 0..points.len() - 1 {
        let p0 = if i == 0 {
            points[0] + (points[0] - points[1])
        } else {
            points[i - 1]
        };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = if i + 2 < points.len() {
            points[i + 2]
        } else {
            points[i + 1] + (points[i + 1] - points[i])
        };

        for step in 0..subdivisions {
            let t = step as f32 / subdivisions as f32;
            let t2 = t * t;
            let t3 = t2 * t;

            let x = 0.5
                * ((2.0 * p1.x)
                    + (-p0.x + p2.x) * t
                    + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                    + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);

            let y = 0.5
                * ((2.0 * p1.y)
                    + (-p0.y + p2.y) * t
                    + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                    + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);

            result.push(Pos2::new(x, y));
        }
    }

    result.push(*points.last().unwrap());
    result
}

impl DrawItem {
    fn paint(&self, painter: &Painter, canvas_origin: Vec2) {
        match self {
            DrawItem::Curve {
                points,
                color,
                width,
            } => {
                if points.len() >= 2 {
                    let smooth_pts = sample_catmull_rom(points, 20);
                    let smooth_pts: Vec<Pos2> = smooth_pts
                        .iter()
                        .map(|p| *p + canvas_origin)
                        .collect();
                    painter.line(smooth_pts, Stroke::new(*width, *color));
                }
            }
            DrawItem::Rectangle {
                start,
                end,
                color,
                width,
                filled,
            } => {
                let rect = Rect::from_two_pos(*start + canvas_origin, *end + canvas_origin);
                let fill = if *filled {
                    *color
                } else {
                    Color32::TRANSPARENT
                };
                let stroke = Stroke::new(*width, *color);
                painter.rect(rect, 0.0, fill, stroke, StrokeKind::Middle);
            }
            DrawItem::Circle {
                center,
                radius,
                color,
                width,
                filled,
            } => {
                let fill = if *filled {
                    *color
                } else {
                    Color32::TRANSPARENT
                };
                let stroke = Stroke::new(*width, *color);
                painter.circle(*center + canvas_origin, *radius, fill, stroke);
            }
        }
    }

    fn handles(&self) -> Vec<Pos2> {
        match self {
            DrawItem::Curve { points, .. } => points.clone(),
            DrawItem::Rectangle { start, end, .. } => {
                let r = Rect::from_two_pos(*start, *end);
                vec![
                    r.left_top(),
                    r.right_top(),
                    r.right_bottom(),
                    r.left_bottom(),
                ]
            }
            DrawItem::Circle { center, radius, .. } => {
                vec![
                    *center + Vec2::new(*radius, 0.0),
                    *center + Vec2::new(-*radius, 0.0),
                    *center + Vec2::new(0.0, *radius),
                    *center + Vec2::new(0.0, -*radius),
                ]
            }
        }
    }

    fn paint_selection(&self, painter: &Painter, canvas_origin: Vec2) {
        let sel_stroke = Stroke::new(1.5, Color32::from_rgb(0, 120, 215));
        match self {
            DrawItem::Curve { points, .. } => {
                // Draw dashed control polygon connecting the control points
                let hull_stroke =
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 120, 215, 140));
                for seg in points.windows(2) {
                    painter.line_segment([seg[0] + canvas_origin, seg[1] + canvas_origin], hull_stroke);
                }
            }
            DrawItem::Rectangle { start, end, .. } => {
                let rect = Rect::from_two_pos(*start + canvas_origin, *end + canvas_origin).expand(3.0);
                painter.rect_stroke(rect, 0.0, sel_stroke, StrokeKind::Outside);
            }
            DrawItem::Circle { center, radius, .. } => {
                painter.circle_stroke(*center + canvas_origin, *radius + 3.0, sel_stroke);
            }
        }

        for h in self.handles() {
            painter.rect(
                Rect::from_center_size(h + canvas_origin, Vec2::splat(12.0)),
                1.0,
                Color32::WHITE,
                sel_stroke,
                StrokeKind::Middle,
            );
        }
    }

    fn hit_test(&self, pos: Pos2, canvas_origin: Vec2) -> bool {
        let tolerance = 8.0;
        match self {
            DrawItem::Curve { points, width, .. } => {
                let pad = tolerance + *width * 0.5;
                if points.iter().any(|p| p.distance(pos) <= pad) {
                    return true;
                }
                let smooth_pts = sample_catmull_rom(&points, 16);
                smooth_pts
                    .windows(2)
                    .any(|seg| dist_to_segment(pos, seg[0], seg[1]) <= pad)
            }
            DrawItem::Rectangle {
                start,
                end,
                filled,
                width,
                ..
            } => {
                let rect = Rect::from_two_pos(*start, *end);
                let pad = tolerance + *width * 0.5;
                if *filled {
                    rect.expand(pad).contains(pos)
                } else {
                    rect.expand(pad).contains(pos) && !rect.shrink(pad).contains(pos)
                }
            }
            DrawItem::Circle {
                center,
                radius,
                filled,
                width,
                ..
            } => {
                let dist = center.distance(pos);
                let pad = tolerance + *width * 0.5;
                if *filled {
                    dist <= *radius + pad
                } else {
                    (dist - *radius).abs() <= pad
                }
            }
        }
    }

    fn translate(&mut self, delta: Vec2) {
        match self {
            DrawItem::Curve { points, .. } => {
                for p in points {
                    *p += delta;
                }
            }
            DrawItem::Rectangle { start, end, .. } => {
                *start += delta;
                *end += delta;
            }
            DrawItem::Circle { center, .. } => {
                *center += delta;
            }
        }
    }

    fn normalize_rect(&mut self) {
        if let DrawItem::Rectangle { start, end, .. } = self {
            let r = Rect::from_two_pos(*start, *end);
            *start = r.min;
            *end = r.max;
        }
    }

    fn drag_handle(&mut self, handle_idx: usize, pos: Pos2) {
        match self {
            DrawItem::Curve { points, .. } => {
                if let Some(pt) = points.get_mut(handle_idx) {
                    *pt = pos;
                }
            }
            DrawItem::Rectangle { start, end, .. } => match handle_idx {
                0 => *start = pos, // Top-Left
                1 => {
                    // Top-Right
                    end.x = pos.x;
                    start.y = pos.y;
                }
                2 => *end = pos, // Bottom-Right
                3 => {
                    // Bottom-Left
                    start.x = pos.x;
                    end.y = pos.y;
                }
                _ => {}
            },
            DrawItem::Circle { center, radius, .. } => {
                *radius = center.distance(pos).max(4.0);
            }
        }
    }
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq == 0.0 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    p.distance(proj)
}

struct DrawingApp {
    tool: Tool,
    color: Color32,
    stroke_width: f32,
    filled: bool,
    items: Vec<DrawItem>,
    current_item: Option<DrawItem>,
    selected_idx: Option<usize>,
    drag_target: Option<DragTarget>,
    text: String,
    file_path: Option<PathBuf>,
    theme: egui::Theme,
    canvas_size: Vec2,
    show_toolbar: bool,
    show_editor: bool,
}

impl Default for DrawingApp {
    fn default() -> Self {
        Self {
            tool: Tool::Curve,
            color: Color32::from_rgb(30, 136, 229),
            stroke_width: 3.0,
            filled: false,
            items: Vec::new(),
            current_item: None,
            selected_idx: None,
            drag_target: None,
            text: String::new(),
            file_path: None,
            theme: egui::Theme::Dark,
            canvas_size: Vec2::new(1600.0, 1200.0),
            show_toolbar: true,
            show_editor: true,
        }
    }
}

impl DrawingApp {
    fn file_path_display(&self) -> String {
        match &self.file_path {
            None => "Untitled.md".to_string(),
            Some(file_path) => format!("{}", file_path.display()),
        }
    }

    fn open_file(&mut self) {
        if let Some(path) = FileDialog::new()
            .add_filter("Text & Code", &["txt", "md", "rs", "toml", "json"])
            .add_filter("All Files", &["*"])
            .pick_file()
        {
            match fs::read_to_string(&path) {
                Ok(content) => {
                    self.text = content;
                    //self.status = format!("Opened {}", path.display());
                    self.file_path = Some(path);
                    //self.dirty = false;
                }
                Err(err) => {
                    //self.status = format!("Failed to open: {err}"),
                }
            }
        }
    }

    fn save_file(&mut self) {
        if let Some(path) = &self.file_path {
            match fs::write(path, &self.text) {
                Ok(_) => {
                    //self.status = format!("Saved to {}", path.display());
                    //self.dirty = false;
                }
                Err(err) => {
                    //self.status = format!("Failed to save: {err}"),
                }
            }
        } else {
            self.save_file_as();
        }
    }

    fn save_file_as(&mut self) {
        if let Some(path) = FileDialog::new().set_file_name("untitled.txt").save_file() {
            match fs::write(&path, &self.text) {
                Ok(_) => {
                    //self.status = format!("Saved to {}", path.display());
                    self.file_path = Some(path);
                    //self.dirty = false;
                }
                Err(err) => {
                    //self.status = format!("Failed to save: {err}"),
                }
            }
        }
    }

    fn finish_active_curve(&mut self) {
        if let Some(DrawItem::Curve {
            points,
            color,
            width,
        }) = self.current_item.take()
        {
            if points.len() >= 2 {
                self.items.push(DrawItem::Curve {
                    points,
                    color,
                    width,
                });
            }
        }
    }
    fn delete_selected(&mut self) {
        if let Some(idx) = self.selected_idx.take() {
            if idx < self.items.len() {
                self.items.remove(idx);
            }
        }
    }
    fn sync_toolbar_from_selected(&mut self) {
        if let Some(idx) = self.selected_idx {
            if let Some(item) = self.items.get(idx) {
                match item {
                    DrawItem::Curve { color, width, .. } => {
                        self.color = *color;
                        self.stroke_width = *width;
                    }
                    DrawItem::Rectangle {
                        color,
                        width,
                        filled,
                        ..
                    }
                    | DrawItem::Circle {
                        color,
                        width,
                        filled,
                        ..
                    } => {
                        self.color = *color;
                        self.stroke_width = *width;
                        self.filled = *filled;
                    }
                }
            }
        }
    }
    fn apply_style_to_selected(&mut self) {
        if let Some(idx) = self.selected_idx {
            if let Some(item) = self.items.get_mut(idx) {
                match item {
                    DrawItem::Curve { color, width, .. } => {
                        *color = self.color;
                        *width = self.stroke_width;
                    }
                    DrawItem::Rectangle {
                        color,
                        width,
                        filled,
                        ..
                    }
                    | DrawItem::Circle {
                        color,
                        width,
                        filled,
                        ..
                    } => {
                        *color = self.color;
                        *width = self.stroke_width;
                        *filled = self.filled;
                    }
                }
            }
        }
    }
}
impl eframe::App for DrawingApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.set_theme(self.theme);
        // Keyboard shortcuts: Ctrl+Z (Undo), Enter/Escape (Finish curve), Delete/Backspace
        ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z) {
                if self.current_item.is_some() {
                    self.current_item = None;
                } else {
                    self.items.pop();
                    self.selected_idx = None;
                }
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
            {
                self.finish_active_curve();
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
            {
                self.delete_selected();
            }
        });

        // TOP MENU BAR
        egui::Panel::top("menu_bar").show_inside(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New (Ctrl+N)").clicked() {
                        *self = Self::default();
                        ui.close();
                    }
                    if ui.button("Open... (Ctrl+O)").clicked() {
                        self.open_file();
                        ui.close();
                    }
                    if ui.button("Save (Ctrl+S)").clicked() {
                        //self.save_file();
                        ui.close();
                    }
                    if ui.button("Save As... (Ctrl+Shift+S)").clicked() {
                        //self.save_file_as();
                        ui.close();
                    }
                    if ui.button("Export As... (Ctrl+Shift+E)").clicked() {
                        //self.save_file_as();
                        ui.close();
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
                    let light_mark = match self.theme {
                        egui::Theme::Light => "✓",
                        egui::Theme::Dark => " ",
                    };
                    if ui.button(format!("{light_mark} Light theme")).clicked() {
                        self.theme = egui::Theme::Light;
                        ui.close();
                    }
                    let dark_mark = match self.theme {
                        egui::Theme::Light => " ",
                        egui::Theme::Dark => "✓",
                    };
                    if ui.button(format!("{dark_mark} Dark theme")).clicked() {
                        self.theme = egui::Theme::Dark;
                        ui.close();
                    }
                });

                ui.with_layout(
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        ui.strong(self.file_path_display());
                    },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let theme_text = if matches!(self.theme, egui::Theme::Light) {
                        "☀ Light Mode"
                    } else {
                        "🌙 Dark Mode"
                    };
                    if ui.button(theme_text).clicked() {
                        match self.theme {
                            egui::Theme::Light => {
                                self.theme = egui::Theme::Dark;
                            }
                            egui::Theme::Dark => {
                                self.theme = egui::Theme::Light;
                            }
                        }
                    }
                });
            });
        });

        // LEFT TOOLBAR
        if self.show_toolbar {
            egui::Panel::left("toolbar")
                .default_size(200.0)
                .show_inside(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label("Tool:");
                        if ui
                            .selectable_value(&mut self.tool, Tool::Select, "↖ Edit")
                            .clicked()
                        {
                            self.finish_active_curve();
                        }
                        if ui
                            .selectable_value(&mut self.tool, Tool::Curve, "〰 Curve")
                            .clicked()
                        {
                            self.selected_idx = None;
                        }
                        if ui
                            .selectable_value(&mut self.tool, Tool::Rectangle, "▭ Rectangle")
                            .clicked()
                        {
                            self.finish_active_curve();
                            self.selected_idx = None;
                        }
                        if ui
                            .selectable_value(&mut self.tool, Tool::Circle, "◯ Circle")
                            .clicked()
                        {
                            self.finish_active_curve();
                            self.selected_idx = None;
                        }
                        ui.separator();
                        let mut style_changed = false;
                        ui.label("Color:");
                        if ui.color_edit_button_srgba(&mut self.color).changed() {
                            style_changed = true;
                        }
                        ui.separator();
                        ui.label("Stroke:");
                        if ui
                            .add(
                                egui::Slider::new(&mut self.stroke_width, 1.0..=20.0).suffix(" px"),
                            )
                            .changed()
                        {
                            style_changed = true;
                        }
                        if self.tool != Tool::Curve {
                            if ui.checkbox(&mut self.filled, "Fill").changed() {
                                style_changed = true;
                            }
                        }
                        // Live-update selected shape or active curve when style changes
                        if style_changed {
                            if self.tool == Tool::Select {
                                self.apply_style_to_selected();
                            } else if let Some(DrawItem::Curve { color, width, .. }) =
                                &mut self.current_item
                            {
                                *color = self.color;
                                *width = self.stroke_width;
                            }
                        }
                        if self.tool == Tool::Curve && self.current_item.is_some() {
                            if ui.button("✓ Finish Curve (Enter)").clicked() {
                                self.finish_active_curve();
                            }
                        }
                        ui.with_layout(
                            egui::Layout::top_down_justified(egui::Align::Center),
                            |ui| {
                                if ui.button("Clear Canvas").clicked() {
                                    self.items.clear();
                                    self.current_item = None;
                                    self.selected_idx = None;
                                }
                                if ui
                                    .add_enabled(
                                        self.selected_idx.is_some(),
                                        egui::Button::new("Delete"),
                                    )
                                    .clicked()
                                {
                                    self.delete_selected();
                                }
                                if ui
                                    .add_enabled(
                                        !self.items.is_empty() || self.current_item.is_some(),
                                        egui::Button::new("Undo (Ctrl+Z)"),
                                    )
                                    .clicked()
                                {
                                    if self.current_item.is_some() {
                                        self.current_item = None;
                                    } else {
                                        self.items.pop();
                                        self.selected_idx = None;
                                    }
                                }
                            },
                        );
                    });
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

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.add_sized(
                            editor_size,
                            egui::TextEdit::multiline(&mut self.text)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                    });
                });
        }

        // CENTER SCROLLABLE DRAWING CANVAS
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both().show(ui, |ui| {
                let (response, painter) =
                //ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
                ui.allocate_painter(self.canvas_size, Sense::click_and_drag());

                let canvas_origin = response.rect.min.to_vec2();

                // White canvas background
                let color = match self.theme {
                    egui::Theme::Light => Color32::WHITE,
                    egui::Theme::Dark => Color32::BLACK,
                };
                painter.rect_filled(response.rect, 0.0, color);
                //painter.rect_filled(Rect::EVERYTHING, 0.0, color);
                match self.tool {
                    Tool::Select => {
                        // Click to select shape
                        if response.clicked() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let pos = pos - canvas_origin;
                                self.selected_idx =
                                    self.items.iter().rposition(|item| item.hit_test(pos, canvas_origin));
                                self.sync_toolbar_from_selected();
                            }
                        }
                        // Start dragging a handle or moving a shape
                        if response.drag_started() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let pos = pos - canvas_origin;
                                let mut target = None;
                                // 1. Check handles of currently selected shape first
                                if let Some(idx) = self.selected_idx {
                                    if let Some(item) = self.items.get_mut(idx) {
                                        item.normalize_rect();
                                        for (h_idx, h_pos) in item.handles().iter().enumerate() {
                                            //let h_pos = *h_pos - canvas_origin;
                                            if h_pos.distance(pos) <= 10.0 {
                                                target = Some(DragTarget::Handle(h_idx));
                                                break;
                                            }
                                        }
                                    }
                                }
                                // 2. Otherwise check if clicking on any shape to select & move
                                if target.is_none() {
                                    if let Some(hit_idx) =
                                        self.items.iter().rposition(|item| item.hit_test(pos, canvas_origin))
                                    {
                                        self.selected_idx = Some(hit_idx);
                                        self.sync_toolbar_from_selected();
                                        target = Some(DragTarget::Move);
                                    } else {
                                        self.selected_idx = None;
                                    }
                                }
                                self.drag_target = target;
                            }
                        } else if response.dragged() {
                            if let (Some(idx), Some(target)) = (self.selected_idx, self.drag_target)
                            {
                                if let Some(item) = self.items.get_mut(idx) {
                                    match target {
                                        DragTarget::Move => {
                                            item.translate(response.drag_delta());
                                        }
                                        DragTarget::Handle(h_idx) => {
                                            if let Some(pos) = response.interact_pointer_pos() {
                                                let pos = pos - canvas_origin;
                                                item.drag_handle(h_idx, pos);
                                            }
                                        }
                                    }
                                }
                            }
                        } else if response.drag_stopped() {
                            if let Some(idx) = self.selected_idx {
                                if let Some(item) = self.items.get_mut(idx) {
                                    item.normalize_rect();
                                }
                            }
                            self.drag_target = None;
                        }
                    }
                    Tool::Curve => {
                        // Click to place control points
                        if response.clicked() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let pos = pos - canvas_origin;
                                match &mut self.current_item {
                                    Some(DrawItem::Curve { points, .. }) => {
                                        if points.last().map_or(true, |p| {
                                            p.distance(pos) > 2.0
                                        }) {
                                            points.push(pos);
                                        }
                                    }
                                    _ => {
                                        self.current_item = Some(DrawItem::Curve {
                                            points: vec![pos],
                                            color: self.color,
                                            width: self.stroke_width,
                                        });
                                    }
                                }
                            }
                        }
                        // Double-click finishes the curve
                        if response.double_clicked() {
                            self.finish_active_curve();
                        }
                    }
                    Tool::Rectangle | Tool::Circle => {
                        if let Some(pointer_pos) = response.interact_pointer_pos() {
                            let pointer_pos = pointer_pos - canvas_origin;
                            if response.drag_started() {
                                self.current_item = Some(match self.tool {
                                    Tool::Rectangle => DrawItem::Rectangle {
                                        start: pointer_pos,
                                        end: pointer_pos,
                                        color: self.color,
                                        width: self.stroke_width,
                                        filled: self.filled,
                                    },
                                    Tool::Circle => DrawItem::Circle {
                                        center: pointer_pos,
                                        radius: 0.0,
                                        color: self.color,
                                        width: self.stroke_width,
                                        filled: self.filled,
                                    },
                                    _ => unreachable!(),
                                });
                            } else if response.dragged() {
                                match &mut self.current_item {
                                    Some(DrawItem::Rectangle { end, .. }) => {
                                        *end = pointer_pos;
                                    }
                                    Some(DrawItem::Circle { center, radius, .. }) => {
                                        *radius = center.distance(pointer_pos);
                                    }
                                    _ => {}
                                }
                            }
                        }
                        if response.drag_stopped() {
                            if let Some(mut item) = self.current_item.take() {
                                item.normalize_rect();
                                self.items.push(item);
                            }
                        }
                    }
                }
                // Render committed shapes
                for item in &self.items {
                    item.paint(&painter, canvas_origin);
                }
                // Render active preview shape (plus live cursor rubber-band & control handles for Curve)
                if let Some(current) = &self.current_item {
                    if let DrawItem::Curve {
                        points,
                        color,
                        width,
                    } = current
                    {
                        let mut preview_points = points.clone();
                        if let Some(hover_pos) = response.hover_pos() {
                            let hover_pos = hover_pos - canvas_origin;
                            preview_points.push(hover_pos);
                        }
                        let previous_points: Vec<Pos2> = preview_points.iter().map(|p|*p-canvas_origin).collect();
                        DrawItem::Curve {
                            points: preview_points,
                            color: *color,
                            width: *width,
                        }
                        .paint(&painter, canvas_origin);
                        current.paint_selection(&painter, canvas_origin);
                    } else {
                        current.paint(&painter, canvas_origin);
                    }
                }
                // Render selection bounding box & control/resize handles on top
                if self.tool == Tool::Select {
                    if let Some(idx) = self.selected_idx {
                        if let Some(item) = self.items.get(idx) {
                            item.paint_selection(&painter, canvas_origin);
                        }
                    }
                }
            });
        });
    }
}
