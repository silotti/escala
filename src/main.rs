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

impl DayShift {
    fn label(&self) -> &'static str {
        match self {
            DayShift::Off => "Folga",
            DayShift::Morning => "Manhã",
            DayShift::Afternoon => "Tarde",
        }
    }
}

struct Employee {
    name: &'static str,
    schedule: [DayShift; 7], // Seg..Dom
}

struct App {
    employees: Vec<Employee>,
    message: String,
}

fn example_employees() -> Vec<Employee> {
    use DayShift::*;
    vec![
        Employee {
            name: "A",
            // A: Seg=Off, Ter..Sáb=Manhã, Dom=Off
            schedule: [Off, Morning, Morning, Morning, Morning, Morning, Off],
        },
        Employee {
            name: "B",
            // B: Seg=Tarde, Ter/Qua=Off, Qui..Dom=Tarde
            schedule: [Afternoon, Off, Off, Afternoon, Afternoon, Afternoon, Afternoon],
        },
        Employee {
            name: "C",
            // C: Seg=Manhã, Ter/Qua=Tarde, Qui/Sex=Off, Sáb/Dom=Manhã
            schedule: [Morning, Afternoon, Afternoon, Off, Off, Morning, Morning],
        },
    ]
}

impl Default for App {
    fn default() -> Self {
        Self {
            employees: example_employees(),
            message: String::new(),
        }
    }
}

fn badge_color(name: &str) -> (Rgb<u8>, Rgb<u8>) {
    // (fundo do badge, cor do texto)
    match name {
        "A" => (Rgb([121, 180, 232]), Rgb([20, 30, 48])), // azul
        "B" => (Rgb([251, 191, 107]), Rgb([20, 30, 48])), // laranja
        "C" => (Rgb([139, 194, 103]), Rgb([20, 30, 48])), // verde
        _ => (Rgb([180, 180, 180]), Rgb([20, 20, 20])),
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Gerador de Escala");
            ui.label("Escolha para cada funcionário o turno de cada dia (ou Folga):");
            ui.add_space(6.0);

            let day_names = ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb", "Dom"];

            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("escala_grid")
                    .striped(true)
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        ui.strong("Func.");
                        for d in day_names {
                            ui.strong(d);
                        }
                        ui.end_row();

                        for emp in self.employees.iter_mut() {
                            let (bg, _) = badge_color(emp.name);
                            ui.horizontal(|ui| {
                                let (rect, _) =
                                    ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                                ui.painter().rect_filled(rect, 6.0, egui::Color32::from_rgb(bg[0], bg[1], bg[2]));
                                ui.strong(emp.name);
                            });

                            for day in 0..7 {
                                egui::ComboBox::from_id_salt((emp.name, day))
                                    .selected_text(emp.schedule[day].label())
                                    .width(74.0)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut emp.schedule[day], DayShift::Off, "Folga");
                                        ui.selectable_value(&mut emp.schedule[day], DayShift::Morning, "Manhã");
                                        ui.selectable_value(&mut emp.schedule[day], DayShift::Afternoon, "Tarde");
                                    });
                            }
                            ui.end_row();
                        }
                    });
            });

            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Carregar exemplo da imagem").clicked() {
                    self.employees = example_employees();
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

/// Retângulo arredondado com antialiasing por SDF (signed distance field)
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
    let (bg, fg) = badge_color(label);
    let x = center_x - size / 2;
    let y = center_y - size / 2;
    draw_rounded_rect(img, x, y, size, size, 12.0, bg);
    draw_text_centered(
        img,
        fg,
        center_x,
        center_y - 1,
        PxScale::from(24.0),
        font_bold,
        label,
    );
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

    // Layout horizontal
    let left_label_cx = 115i32;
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

    // Rótulos das linhas de turno
    draw_text_centered(&mut img, dark, 70, row_morning_cy - 12, scale_label, &font_bold, "Manhã");
    draw_text_centered(&mut img, muted, 70, row_morning_cy + 18, scale_sub, &font_reg, "8h–17h24");

    draw_text_centered(&mut img, dark, 70, row_afternoon_cy - 12, scale_label, &font_bold, "Tarde");
    draw_text_centered(&mut img, muted, 70, row_afternoon_cy + 18, scale_sub, &font_reg, "9h36–19h");

    // Badges por dia/turno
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

    // Rótulo "Quem folga" em duas linhas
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

    // Linha divisória
    let div_y = 490.0;
    draw_line_segment_mut(&mut img, (32.0, div_y), (1468.0, div_y), divider);

    // Linha Total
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

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([980.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Gerador de Escala",
        options,
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )
}