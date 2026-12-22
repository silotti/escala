use ab_glyph::{FontRef, PxScale};
use eframe::egui;
use image::{Rgb, RgbImage};
use imageproc::drawing::{draw_line_segment_mut, draw_text_mut, text_size};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DayShift {
    Off,
    Morning,
    Afternoon,
}

struct Employee {
    name: &'static str,
    schedule: [DayShift; 7], // Seg..Dom
}

#[derive(Clone, Copy)]
struct DragState {
    emp_idx: usize,
    day: usize,
}

struct App {
    employees: Vec<Employee>,
    message: String,
    dragging: Option<DragState>,
}

fn example_employees() -> Vec<Employee> {
    use DayShift::*;
    vec![
        Employee {
            name: "A",
            schedule: [Off, Morning, Morning, Morning, Morning, Morning, Off],
        },
        Employee {
            name: "B",
            schedule: [Afternoon, Off, Off, Afternoon, Afternoon, Afternoon, Afternoon],
        },
        Employee {
            name: "C",
            schedule: [Morning, Afternoon, Afternoon, Off, Off, Morning, Morning],
        },
    ]
}

impl Default for App {
    fn default() -> Self {
        Self {
            employees: example_employees(),
            message: String::new(),
            dragging: None,
        }
    }
}

fn badge_colors_ui(name: &str) -> (egui::Color32, egui::Color32) {
    match name {
        "A" => (
            egui::Color32::from_rgb(121, 180, 232),
            egui::Color32::from_rgb(20, 30, 48),
        ),
        "B" => (
            egui::Color32::from_rgb(251, 191, 107),
            egui::Color32::from_rgb(20, 30, 48),
        ),
        "C" => (
            egui::Color32::from_rgb(139, 194, 103),
            egui::Color32::from_rgb(20, 30, 48),
        ),
        _ => (
            egui::Color32::from_rgb(180, 180, 180),
            egui::Color32::from_rgb(20, 20, 20),
        ),
    }
}

impl App {
    fn handle_drag(&mut self, ctx: &egui::Context, zones: &[(usize, DayShift, egui::Rect)]) {
        let Some(drag) = self.dragging else { return; };

        let pointer_pos = ctx
            .input(|i| i.pointer.interact_pos())
            .or_else(|| ctx.input(|i| i.pointer.latest_pos()));

        // Célula alvo válida: mesma coluna do dia
        let mut hover: Option<(usize, DayShift, egui::Rect)> = None;
        if let Some(pos) = pointer_pos {
            for (day, shift, rect) in zones {
                if *day == drag.day && rect.contains(pos) {
                    hover = Some((*day, *shift, *rect));
                    break;
                }
            }
        }

        // Destaca a célula alvo
        if let Some((_, _, rect)) = hover {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_highlight"),
            ));
            painter.rect_stroke(
                rect.shrink(1.0),
                egui::Rounding::same(10.0),
                egui::Stroke::new(2.5, egui::Color32::from_rgb(80, 140, 230)),
            );
        }

        // Quadradinho "fantasma" seguindo o mouse
        if let Some(pos) = pointer_pos {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("drag_ghost"),
            ));
            let size = 38.0;
            let rect = egui::Rect::from_center_size(pos, egui::vec2(size, size));
            let (bgc, fgc) = badge_colors_ui(self.employees[drag.emp_idx].name);
            painter.rect_filled(rect, egui::Rounding::same(10.0), bgc);
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.employees[drag.emp_idx].name,
                egui::FontId::proportional(17.0),
                fgc,
            );
        }

        // Soltou o mouse
        if ctx.input(|i| i.pointer.any_released()) {
            if let Some((day, shift, _)) = hover {
                self.employees[drag.emp_idx].schedule[day] = shift;
            }
            self.dragging = None;
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.dragging = None;
        }

        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut drop_zones: Vec<(usize, DayShift, egui::Rect)> = Vec::new();

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Gerador de Escala");
            ui.label(
                "Arraste os quadradinhos coloridos entre Manhã, Tarde e Folga (na mesma coluna do dia).",
            );
            ui.add_space(10.0);

            let day_names = ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb", "Dom"];
            let label_w = 120.0;
            let cell_w = 122.0;
            let cell_h = 58.0;
            let cell_spacing = 8.0;
            let header_h = 26.0;

            // Cabeçalho com larguras exatas iguais às células
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = cell_spacing;

                let (label_rect, _) =
                    ui.allocate_exact_size(egui::vec2(label_w, header_h), egui::Sense::hover());
                let text_color = ui.visuals().text_color();
                ui.painter().text(
                    label_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Turno",
                    egui::FontId::proportional(15.0),
                    text_color,
                );

                for d in day_names {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(cell_w, header_h), egui::Sense::hover());
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        d,
                        egui::FontId::proportional(15.0),
                        text_color,
                    );
                }
            });
            ui.add_space(4.0);

            // Linhas: Manhã, Tarde e Folga
            let rows = [
                (DayShift::Morning, "Manhã", "8h–17h24"),
                (DayShift::Afternoon, "Tarde", "9h36–19h"),
                (DayShift::Off, "Folga", ""),
            ];

            for (shift, title, subtitle) in rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = cell_spacing;

                    let (label_rect, _) =
                        ui.allocate_exact_size(egui::vec2(label_w, cell_h), egui::Sense::hover());
                    let text_color = ui.visuals().text_color();
                    let c = text_color;
                    let weak_color =
                        egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 150);

                    {
                        let painter = ui.painter();
                        painter.text(
                            egui::pos2(label_rect.left() + 4.0, label_rect.center().y - 8.0),
                            egui::Align2::LEFT_CENTER,
                            title,
                            egui::FontId::proportional(15.0),
                            text_color,
                        );
                        if !subtitle.is_empty() {
                            painter.text(
                                egui::pos2(label_rect.left() + 4.0, label_rect.center().y + 12.0),
                                egui::Align2::LEFT_CENTER,
                                subtitle,
                                egui::FontId::proportional(12.0),
                                weak_color,
                            );
                        }
                    }

                    for day in 0..7 {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(cell_w, cell_h),
                            egui::Sense::hover(),
                        );

                        let bg = match shift {
                            DayShift::Off => egui::Color32::from_rgb(245, 246, 248),
                            _ => egui::Color32::from_rgb(250, 251, 252),
                        };
                        ui.painter().rect_filled(rect, egui::Rounding::same(10.0), bg);

                        // Funcionários desta célula (ignora o que está sendo arrastado)
                        let mut members: Vec<usize> = Vec::new();
                        for emp_idx in 0..self.employees.len() {
                            if self.employees[emp_idx].schedule[day] == shift {
                                if let Some(d) = self.dragging {
                                    if d.emp_idx == emp_idx && d.day == day {
                                        continue;
                                    }
                                }
                                members.push(emp_idx);
                            }
                        }

                        let size = 38.0;
                        let gap = 4.0;
                        let n = members.len() as f32;
                        let total_w = n * size + (n - 1.0).max(0.0) * gap;
                        let start_cx = rect.center().x - total_w / 2.0 + size / 2.0;

                        for (i, &emp_idx) in members.iter().enumerate() {
                            let center = egui::pos2(
                                start_cx + i as f32 * (size + gap),
                                rect.center().y,
                            );
                            let brect = egui::Rect::from_center_size(
                                center,
                                egui::vec2(size, size),
                            );
                            let id = ui.id().with(("emp_badge", emp_idx, day));
                            let resp = ui.interact(brect, id, egui::Sense::drag());

                            let (bgc, fgc) = badge_colors_ui(self.employees[emp_idx].name);
                            let painter = ui.painter();
                            painter.rect_filled(brect, egui::Rounding::same(10.0), bgc);
                            painter.text(
                                center,
                                egui::Align2::CENTER_CENTER,
                                self.employees[emp_idx].name,
                                egui::FontId::proportional(17.0),
                                fgc,
                            );

                            if resp.drag_started() {
                                self.dragging = Some(DragState { emp_idx, day });
                            }
                        }

                        drop_zones.push((day, shift, rect));
                    }
                });
                ui.add_space(6.0);
            }

            ui.add_space(6.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Carregar exemplo da imagem").clicked() {
                    self.employees = example_employees();
                    self.dragging = None;
                    self.message = "Exemplo carregado.".into();
                }
                if ui.button("Gerar Imagem").clicked() {
                    match generate_image(&self.employees) {
                        Ok(p) => self.message = format!("Imagem gerada: {}", p),
                        Err(e) => self.message = format!("Erro: {}", e),
                    }
                }
            });
            ui.label(&self.message);
        });

        self.handle_drag(ctx, &drop_zones);
    }
}

/* ----------------------- RENDERIZAÇÃO DA IMAGEM ----------------------- */

fn find_font(candidates: &[&str], fallback: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    for p in candidates {
        if let Ok(d) = std::fs::read(p) {
            return Ok(d);
        }
    }
    if let Ok(d) = std::fs::read(fallback) {
        return Ok(d);
    }
    Err("Nenhuma fonte encontrada. Coloque 'escala_font.ttf' e/ou 'escala_font_bold.ttf' na pasta.".into())
}

fn load_fonts() -> Result<(Vec<u8>, Vec<u8>), Box<dyn std::error::Error>> {
    let regular_paths = [
        "escala_font.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ];
    let bold_paths = [
        "escala_font_bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "C:\\Windows\\Fonts\\segoeuib.ttf",
        "C:\\Windows\\Fonts\\arialbd.ttf",
    ];

    let regular = find_font(&regular_paths, "escala_font.ttf")?;
    let bold = find_font(&bold_paths, "escala_font.ttf").unwrap_or_else(|_| regular.clone());
    Ok((regular, bold))
}

fn badge_color_img(name: &str) -> (Rgb<u8>, Rgb<u8>) {
    match name {
        "A" => (Rgb([121, 180, 232]), Rgb([20, 30, 48])),
        "B" => (Rgb([251, 191, 107]), Rgb([20, 30, 48])),
        "C" => (Rgb([139, 194, 103]), Rgb([20, 30, 48])),
        _ => (Rgb([180, 180, 180]), Rgb([20, 20, 20])),
    }
}

fn draw_rounded_rect(
    img: &mut RgbImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: f32,
    color: Rgb<u8>,
) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(img.width() as i32);
    let y1 = (y + h).min(img.height() as i32);

    let cx = x as f32 + w as f32 / 2.0;
    let cy = y as f32 + h as f32 / 2.0;
    let hx = (w as f32 / 2.0 - radius).max(0.0);
    let hy = (h as f32 / 2.0 - radius).max(0.0);

    for py in y0..y1 {
        for px in x0..x1 {
            let pxc = px as f32 + 0.5 - cx;
            let pyc = py as f32 + 0.5 - cy;
            let qx = pxc.abs() - hx;
            let qy = pyc.abs() - hy;
            let dist = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt()
                + qx.max(qy).min(0.0)
                - radius;
            let alpha = (0.5 - dist).clamp(0.0, 1.0);
            if alpha > 0.0 {
                let p = img.get_pixel_mut(px as u32, py as u32);
                let r = (p[0] as f32 * (1.0 - alpha) + color[0] as f32 * alpha) as u8;
                let g = (p[1] as f32 * (1.0 - alpha) + color[1] as f32 * alpha) as u8;
                let b = (p[2] as f32 * (1.0 - alpha) + color[2] as f32 * alpha) as u8;
                *p = Rgb([r, g, b]);
            }
        }
    }
}

fn draw_text_centered(
    img: &mut RgbImage,
    color: Rgb<u8>,
    center_x: i32,
    center_y: i32,
    scale: PxScale,
    font: &FontRef,
    text: &str,
) {
    let (tw, th) = text_size(scale, font, text);
    let x = center_x - (tw as i32) / 2;
    let y = center_y - (th as i32) / 2;
    draw_text_mut(img, color, x, y, scale, font, text);
}

fn draw_badge(
    img: &mut RgbImage,
    center_x: i32,
    center_y: i32,
    size: i32,
    label: &str,
    font_bold: &FontRef,
) {
    let (bg, fg) = badge_color_img(label);
    let x = center_x - size / 2;
    let y = center_y - size / 2;
    draw_rounded_rect(img, x, y, size, size, 12.0, bg);
    draw_text_centered(img, fg, center_x, center_y - 1, PxScale::from(24.0), font_bold, label);
}

fn draw_badges_row(
    img: &mut RgbImage,
    center_x: i32,
    center_y: i32,
    names: &[&str],
    size: i32,
    gap: i32,
    font_bold: &FontRef,
) {
    if names.is_empty() {
        return;
    }
    let n = names.len() as i32;
    let total_w = n * size + (n - 1) * gap;
    let start_x = center_x - total_w / 2 + size / 2;

    for (idx, name) in names.iter().enumerate() {
        let cx = start_x + idx as i32 * (size + gap);
        draw_badge(img, cx, center_y, size, name, font_bold);
    }
}

fn generate_image(employees: &[Employee]) -> Result<String, Box<dyn std::error::Error>> {
    let width = 1500u32;
    let height = 560u32;
    let mut img = RgbImage::from_pixel(width, height, Rgb([255, 255, 255]));

    let (reg_data, bold_data) = load_fonts()?;
    let font_reg = FontRef::try_from_slice(&reg_data)?;
    let font_bold = FontRef::try_from_slice(&bold_data)?;

    let dark = Rgb([28, 32, 38]);
    let muted = Rgb([110, 116, 125]);
    let header_bg = Rgb([241, 242, 244]);
    let header_text = Rgb([92, 97, 105]);
    let divider = Rgb([229, 231, 235]);

    let day_headers = ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb", "Dom"];

    let col_start = 205i32;
    let col_w = 181i32;
    let col_center = |i: usize| -> i32 { col_start + (i as i32) * col_w + col_w / 2 };

    let bar_x = 28i32;
    let bar_w = 1444i32;
    let bar_h = 56i32;

    let scale_header = PxScale::from(23.0);
    let scale_label = PxScale::from(24.0);
    let scale_sub = PxScale::from(18.0);
    let scale_total = PxScale::from(23.0);

    /* ---------- TABELA 1: ESCALA (Manhã / Tarde) ---------- */
    let top_bar_y = 20i32;
    draw_rounded_rect(&mut img, bar_x, top_bar_y, bar_w, bar_h, 14.0, header_bg);

    draw_text_centered(&mut img, header_text, 70, top_bar_y + bar_h / 2, scale_header, &font_bold, "Turno");
    for (i, d) in day_headers.iter().enumerate() {
        draw_text_centered(&mut img, header_text, col_center(i), top_bar_y + bar_h / 2, scale_header, &font_bold, d);
    }

    let row_morning_cy = 118i32;
    let row_afternoon_cy = 222i32;
    let badge_size = 52i32;
    let badge_gap = 4i32;

    draw_text_centered(&mut img, dark, 70, row_morning_cy - 12, scale_label, &font_bold, "Manhã");
    draw_text_centered(&mut img, muted, 70, row_morning_cy + 18, scale_sub, &font_reg, "8h–17h24");

    draw_text_centered(&mut img, dark, 70, row_afternoon_cy - 12, scale_label, &font_bold, "Tarde");
    draw_text_centered(&mut img, muted, 70, row_afternoon_cy + 18, scale_sub, &font_reg, "9h36–19h");

    for day in 0..7 {
        let mut m_emps: Vec<&str> = Vec::new();
        let mut a_emps: Vec<&str> = Vec::new();

        for emp in employees {
            match emp.schedule[day] {
                DayShift::Morning => m_emps.push(emp.name),
                DayShift::Afternoon => a_emps.push(emp.name),
                DayShift::Off => {}
            }
        }

        draw_badges_row(&mut img, col_center(day), row_morning_cy, &m_emps, badge_size, badge_gap, &font_bold);
        draw_badges_row(&mut img, col_center(day), row_afternoon_cy, &a_emps, badge_size, badge_gap, &font_bold);
    }

    /* ---------- TABELA 2: FOLGAS E TOTAL ---------- */
    let bottom_bar_y = 328i32;
    draw_rounded_rect(&mut img, bar_x, bottom_bar_y, bar_w, bar_h, 14.0, header_bg);

    draw_text_centered(&mut img, header_text, 75, bottom_bar_y + bar_h / 2, scale_header, &font_bold, "Folgas");
    for (i, d) in day_headers.iter().enumerate() {
        draw_text_centered(&mut img, header_text, col_center(i), bottom_bar_y + bar_h / 2, scale_header, &font_bold, d);
    }

    let row_off_cy = 438i32;
    let off_badge_size = 50i32;

    draw_text_centered(&mut img, dark, 62, row_off_cy - 12, PxScale::from(22.0), &font_bold, "Quem");
    draw_text_centered(&mut img, dark, 62, row_off_cy + 14, PxScale::from(22.0), &font_bold, "folga");

    for day in 0..7 {
        let off_emps: Vec<&str> = employees
            .iter()
            .filter(|e| e.schedule[day] == DayShift::Off)
            .map(|e| e.name)
            .collect();

        if off_emps.is_empty() {
            draw_text_centered(
                &mut img,
                muted,
                col_center(day),
                row_off_cy,
                PxScale::from(20.0),
                &font_reg,
                "ninguém",
            );
        } else {
            draw_badges_row(
                &mut img,
                col_center(day),
                row_off_cy,
                &off_emps,
                off_badge_size,
                badge_gap,
                &font_bold,
            );
        }
    }

    let div_y = 490.0;
    draw_line_segment_mut(&mut img, (32.0, div_y), (1468.0, div_y), divider);

    let total_cy = 524i32;
    draw_text_centered(&mut img, dark, 55, total_cy, scale_total, &font_bold, "Total");

    for day in 0..7 {
        let working = employees
            .iter()
            .filter(|e| e.schedule[day] != DayShift::Off)
            .count();
        draw_text_centered(
            &mut img,
            dark,
            col_center(day),
            total_cy,
            scale_total,
            &font_bold,
            &working.to_string(),
        );
    }

    let out = "escala.png";
    img.save(out)?;
    Ok(out.to_string())
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1080.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Gerador de Escala",
        options,
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )
}