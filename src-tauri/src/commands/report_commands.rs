use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
use serde_json::Value;

const PAGE_W: f32 = 612.0; // US Letter width in points (8.5 in)
const PAGE_H: f32 = 792.0; // US Letter height in points (11 in)
const MARGIN_X: f32 = 42.0;
const MARGIN_TOP: f32 = 42.0;
const MARGIN_BOTTOM: f32 = 46.0;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN_X;

const FONT_REGULAR: Name = Name(b"F1");
const FONT_BOLD: Name = Name(b"F2");
const FONT_MONO: Name = Name(b"F3");

// Muted steel-blue primary accent matching ArmoryVault v4 visual identity.
const ACCENT_RGB: (f32, f32, f32) = (0.20, 0.36, 0.54);
const TEXT_DARK: (f32, f32, f32) = (0.09, 0.11, 0.14);
const TEXT_MUTED: (f32, f32, f32) = (0.38, 0.43, 0.49);
const RULE_GRAY: (f32, f32, f32) = (0.82, 0.85, 0.89);
const FILL_LIGHT: (f32, f32, f32) = (0.95, 0.96, 0.98);

#[derive(Clone, Copy)]
enum FontStyle {
    Regular,
    Bold,
    Mono,
}

impl FontStyle {
    fn name(self) -> Name<'static> {
        match self {
            FontStyle::Regular => FONT_REGULAR,
            FontStyle::Bold => FONT_BOLD,
            FontStyle::Mono => FONT_MONO,
        }
    }

    fn avg_char_width_ratio(self) -> f32 {
        match self {
            FontStyle::Regular => 0.52,
            FontStyle::Bold => 0.56,
            FontStyle::Mono => 0.60,
        }
    }
}

/// Sanitizes UTF-8 text to printable ASCII/WinAnsi safe for Standard-14 Type-1 PDF fonts.
fn sanitize_pdf_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201C}' | '\u{201D}' => out.push('"'),
            '\u{2013}' | '\u{2014}' => out.push('-'),
            '\u{2022}' => out.push('*'),
            '\u{00A7}' => out.push_str("Sec. "),
            '\u{00B0}' => out.push_str(" deg"),
            '\u{2026}' => out.push_str("..."),
            '\r' => {}
            '\n' | '\t' => out.push(' '),
            c if (0x20..=0x7E).contains(&(c as u32)) => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn wrap_text(text: &str, max_width_pt: f32, font_size: f32, style: FontStyle) -> Vec<String> {
    let clean = sanitize_pdf_text(text);
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return vec![String::new()];
    }

    let approx_char_w = (font_size * style.avg_char_width_ratio()).max(1.0);
    let max_chars = ((max_width_pt / approx_char_w).floor() as usize).max(8);

    let mut lines = Vec::new();
    let mut current = String::new();

    for word in trimmed.split_whitespace() {
        if current.is_empty() {
            if word.len() <= max_chars {
                current.push_str(word);
            } else {
                let mut rest = word;
                while rest.len() > max_chars {
                    lines.push(rest[..max_chars].to_string());
                    rest = &rest[max_chars..];
                }
                current.push_str(rest);
            }
        } else if current.len() + 1 + word.len() <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(current);
            current = String::new();
            if word.len() <= max_chars {
                current.push_str(word);
            } else {
                let mut rest = word;
                while rest.len() > max_chars {
                    lines.push(rest[..max_chars].to_string());
                    rest = &rest[max_chars..];
                }
                current.push_str(rest);
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn mask_serial(serial: &str, mask: bool) -> String {
    let s = serial.trim();
    if s.is_empty() {
        return "N/A".to_string();
    }
    if !mask {
        return s.to_string();
    }
    if s.len() > 4 {
        format!("***-{}", &s[s.len() - 4..])
    } else {
        "***-REDACTED".to_string()
    }
}

fn str_field(val: &Value, key: &str, fallback: &str) -> String {
    match val.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => if *b { "Yes".to_string() } else { "No".to_string() },
        _ => fallback.to_string(),
    }
}

fn num_field(val: &Value, key: &str) -> f64 {
    match val.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.replace(['$', ','], "").trim().parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn format_money(amount: f64) -> String {
    let neg = amount < 0.0;
    let abs = amount.abs();
    let cents_total = (abs * 100.0).round() as u64;
    let dollars = cents_total / 100;
    let cents = cents_total % 100;
    let d_str = dollars.to_string();
    let mut with_commas = String::with_capacity(d_str.len() + d_str.len() / 3);
    for (i, ch) in d_str.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            with_commas.push(',');
        }
        with_commas.push(ch);
    }
    let formatted_dollars: String = with_commas.chars().rev().collect();
    if neg {
        format!("-${}.{:02}", formatted_dollars, cents)
    } else {
        format!("${}.{:02}", formatted_dollars, cents)
    }
}

struct PdfBuilder {
    pages: Vec<Content>,
    current: Content,
    cursor_y: f32,
    footer_left: String,
    footer_right: String,
}

impl PdfBuilder {
    fn new(footer_left: impl Into<String>, footer_right: impl Into<String>) -> Self {
        Self {
            pages: Vec::new(),
            current: Content::new(),
            cursor_y: PAGE_H - MARGIN_TOP,
            footer_left: sanitize_pdf_text(&footer_left.into()),
            footer_right: sanitize_pdf_text(&footer_right.into()),
        }
    }

    fn ensure_space(&mut self, height_needed: f32) {
        if self.cursor_y - height_needed < MARGIN_BOTTOM {
            self.new_page();
        }
    }

    fn new_page(&mut self) {
        let finished = std::mem::replace(&mut self.current, Content::new());
        self.pages.push(finished);
        self.cursor_y = PAGE_H - MARGIN_TOP;
    }

    fn draw_text(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        size: f32,
        style: FontStyle,
        rgb: (f32, f32, f32),
    ) {
        let clean = sanitize_pdf_text(text);
        self.current.save_state();
        self.current.set_fill_rgb(rgb.0, rgb.1, rgb.2);
        self.current.begin_text();
        self.current.set_font(style.name(), size);
        self.current.next_line(x, y);
        self.current.show(Str(clean.as_bytes()));
        self.current.end_text();
        self.current.restore_state();
    }

    fn draw_filled_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: (f32, f32, f32)) {
        self.current.save_state();
        self.current.set_fill_rgb(rgb.0, rgb.1, rgb.2);
        self.current.rect(x, y, w, h);
        self.current.fill_nonzero();
        self.current.restore_state();
    }

    fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, rgb: (f32, f32, f32)) {
        self.current.save_state();
        self.current.set_stroke_rgb(rgb.0, rgb.1, rgb.2);
        self.current.set_line_width(width);
        self.current.move_to(x1, y1);
        self.current.line_to(x2, y2);
        self.current.stroke();
        self.current.restore_state();
    }

    fn draw_stroked_rect(
        &mut self,
        rect: Rect,
        line_w: f32,
        fill_rgb: Option<(f32, f32, f32)>,
        stroke_rgb: (f32, f32, f32),
    ) {
        self.current.save_state();
        if let Some((r, g, b)) = fill_rgb {
            self.current.set_fill_rgb(r, g, b);
        }
        self.current.set_stroke_rgb(stroke_rgb.0, stroke_rgb.1, stroke_rgb.2);
        self.current.set_line_width(line_w);
        self.current
            .rect(rect.x1, rect.y1, rect.x2 - rect.x1, rect.y2 - rect.y1);
        if fill_rgb.is_some() {
            self.current.fill_nonzero_and_stroke();
        } else {
            self.current.stroke();
        }
        self.current.restore_state();
    }

    fn add_document_header(&mut self, title: &str, subtitle: &str, right_meta: &str) {
        self.ensure_space(54.0);
        // Subtle top accent bar
        self.draw_filled_rect(MARGIN_X, self.cursor_y - 4.0, CONTENT_W, 4.0, ACCENT_RGB);
        self.cursor_y -= 22.0;

        self.draw_text(MARGIN_X, self.cursor_y, title, 15.0, FontStyle::Bold, TEXT_DARK);
        if !right_meta.is_empty() {
            let clean_meta = sanitize_pdf_text(right_meta);
            // Standard 14 Courier has an exact fixed advance of 600/1000 em per glyph.
            let approx_w = clean_meta.len() as f32 * 8.5 * 0.60;
            let rx = (PAGE_W - MARGIN_X - approx_w).max(MARGIN_X + 260.0);
            self.draw_text(rx, self.cursor_y + 2.0, &clean_meta, 8.5, FontStyle::Mono, TEXT_MUTED);
        }
        self.cursor_y -= 14.0;

        self.draw_text(MARGIN_X, self.cursor_y, subtitle, 8.5, FontStyle::Regular, TEXT_MUTED);
        self.cursor_y -= 8.0;

        self.draw_line(
            MARGIN_X,
            self.cursor_y,
            PAGE_W - MARGIN_X,
            self.cursor_y,
            0.8,
            RULE_GRAY,
        );
        self.cursor_y -= 14.0;
    }

    fn add_section_heading(&mut self, title: &str) {
        self.ensure_space(28.0);
        self.draw_filled_rect(MARGIN_X, self.cursor_y - 16.0, CONTENT_W, 18.0, FILL_LIGHT);
        self.draw_filled_rect(MARGIN_X, self.cursor_y - 16.0, 3.0, 18.0, ACCENT_RGB);
        self.draw_text(
            MARGIN_X + 9.0,
            self.cursor_y - 11.0,
            title,
            9.5,
            FontStyle::Bold,
            TEXT_DARK,
        );
        self.cursor_y -= 24.0;
    }

    fn add_kv_grid(&mut self, pairs: &[(&str, String)], cols: usize) {
        let cols = cols.max(1);
        let col_w = CONTENT_W / cols as f32;
        for chunk in pairs.chunks(cols) {
            let mut max_lines = 1usize;
            let mut wrapped: Vec<(&str, Vec<String>)> = Vec::with_capacity(chunk.len());
            for (label, val) in chunk {
                let lines = wrap_text(val, col_w - 12.0, 9.0, FontStyle::Regular);
                max_lines = max_lines.max(lines.len());
                wrapped.push((*label, lines));
            }
            let row_h = 12.0 + (max_lines as f32 * 11.5) + 8.0;
            self.ensure_space(row_h);

            let top_y = self.cursor_y;
            let bottom_y = top_y - row_h + 4.0;
            self.draw_stroked_rect(
                Rect::new(MARGIN_X, bottom_y, MARGIN_X + CONTENT_W, bottom_y + row_h - 4.0),
                0.5,
                None,
                RULE_GRAY,
            );

            for (i, (label, lines)) in wrapped.iter().enumerate() {
                let x = MARGIN_X + i as f32 * col_w + 6.0;
                if i > 0 {
                    self.draw_line(
                        MARGIN_X + i as f32 * col_w,
                        bottom_y,
                        MARGIN_X + i as f32 * col_w,
                        top_y,
                        0.4,
                        RULE_GRAY,
                    );
                }
                self.draw_text(x, top_y - 10.0, label, 7.0, FontStyle::Bold, TEXT_MUTED);
                for (li, line) in lines.iter().enumerate() {
                    self.draw_text(
                        x,
                        top_y - 21.0 - li as f32 * 11.0,
                        line,
                        9.0,
                        FontStyle::Regular,
                        TEXT_DARK,
                    );
                }
            }
            self.cursor_y -= row_h + 2.0;
        }
        self.cursor_y -= 4.0;
    }

    fn add_paragraph(&mut self, text: &str, size: f32, style: FontStyle, rgb: (f32, f32, f32)) {
        let lines = wrap_text(text, CONTENT_W, size, style);
        let line_h = size + 3.5;
        for line in lines {
            self.ensure_space(line_h + 2.0);
            self.draw_text(MARGIN_X, self.cursor_y - size, &line, size, style, rgb);
            self.cursor_y -= line_h;
        }
        self.cursor_y -= 4.0;
    }

    fn draw_table_header(&mut self, headers: &[&str], widths: &[f32]) {
        let h = 18.0;
        self.draw_filled_rect(MARGIN_X, self.cursor_y - h, CONTENT_W, h, ACCENT_RGB);
        let mut x = MARGIN_X;
        for (idx, header) in headers.iter().enumerate() {
            let w = widths[idx];
            self.draw_text(
                x + 4.0,
                self.cursor_y - 12.5,
                header,
                7.8,
                FontStyle::Bold,
                (1.0, 1.0, 1.0),
            );
            x += w;
        }
        self.cursor_y -= h;
    }

    fn add_table(&mut self, headers: &[&str], col_weights: &[f32], rows: &[Vec<String>]) {
        let total_w: f32 = col_weights.iter().sum();
        let widths: Vec<f32> = col_weights
            .iter()
            .map(|w| CONTENT_W * (*w / total_w))
            .collect();

        self.ensure_space(36.0);
        self.draw_table_header(headers, &widths);

        if rows.is_empty() {
            self.draw_stroked_rect(
                Rect::new(MARGIN_X, self.cursor_y - 20.0, MARGIN_X + CONTENT_W, self.cursor_y),
                0.5,
                None,
                RULE_GRAY,
            );
            self.draw_text(
                MARGIN_X + 6.0,
                self.cursor_y - 13.0,
                "No records listed.",
                8.5,
                FontStyle::Regular,
                TEXT_MUTED,
            );
            self.cursor_y -= 26.0;
            return;
        }

        for (row_idx, row) in rows.iter().enumerate() {
            let mut wrapped_cells: Vec<Vec<String>> = Vec::with_capacity(widths.len());
            let mut max_lines = 1usize;
            for (ci, w) in widths.iter().enumerate() {
                let cell = row.get(ci).map(|s| s.as_str()).unwrap_or("");
                let lines = wrap_text(cell, (w - 8.0).max(20.0), 8.0, FontStyle::Regular);
                max_lines = max_lines.max(lines.len());
                wrapped_cells.push(lines);
            }

            let row_h = (max_lines as f32 * 10.5) + 8.0;
            if self.cursor_y - row_h < MARGIN_BOTTOM {
                self.new_page();
                self.draw_table_header(headers, &widths);
            }

            let bottom_y = self.cursor_y - row_h;
            let fill = if row_idx % 2 == 1 { Some(FILL_LIGHT) } else { None };
            self.draw_stroked_rect(
                Rect::new(MARGIN_X, bottom_y, MARGIN_X + CONTENT_W, bottom_y + row_h),
                0.4,
                fill,
                RULE_GRAY,
            );

            let mut x = MARGIN_X;
            for (ci, lines) in wrapped_cells.iter().enumerate() {
                for (li, line) in lines.iter().enumerate() {
                    self.draw_text(
                        x + 4.0,
                        self.cursor_y - 11.0 - li as f32 * 10.5,
                        line,
                        8.0,
                        FontStyle::Regular,
                        TEXT_DARK,
                    );
                }
                x += widths[ci];
            }
            self.cursor_y = bottom_y;
        }
        self.cursor_y -= 10.0;
    }

    fn add_signature_block(&mut self, labels: &[&str]) {
        self.ensure_space(56.0);
        self.cursor_y -= 10.0;
        let count = labels.len().max(1);
        let gap = 18.0;
        let box_w = (CONTENT_W - gap * (count as f32 - 1.0)) / count as f32;
        let line_y = self.cursor_y - 24.0;

        for (i, label) in labels.iter().enumerate() {
            let x = MARGIN_X + i as f32 * (box_w + gap);
            self.draw_line(x, line_y, x + box_w, line_y, 0.7, TEXT_DARK);
            self.draw_text(x, line_y - 11.0, label, 7.5, FontStyle::Regular, TEXT_MUTED);
        }
        self.cursor_y = line_y - 22.0;
    }

    fn finish(mut self) -> Vec<u8> {
        self.pages.push(self.current);
        let total_pages = self.pages.len();

        let mut pdf = Pdf::new();
        let catalog_id = Ref::new(1);
        let page_tree_id = Ref::new(2);
        let font_reg_id = Ref::new(3);
        let font_bold_id = Ref::new(4);
        let font_mono_id = Ref::new(5);

        let mut page_ids = Vec::with_capacity(total_pages);
        let mut next_id = 6i32;

        // Pre-allocate object IDs for each page and its content stream.
        let mut pairs = Vec::with_capacity(total_pages);
        for _ in 0..total_pages {
            let pid = Ref::new(next_id);
            let cid = Ref::new(next_id + 1);
            next_id += 2;
            page_ids.push(pid);
            pairs.push((pid, cid));
        }

        pdf.catalog(catalog_id).pages(page_tree_id);
        pdf.pages(page_tree_id)
            .kids(page_ids.iter().copied())
            .count(total_pages as i32);

        pdf.type1_font(font_reg_id).base_font(Name(b"Helvetica"));
        pdf.type1_font(font_bold_id)
            .base_font(Name(b"Helvetica-Bold"));
        pdf.type1_font(font_mono_id).base_font(Name(b"Courier"));

        for (idx, ((page_id, content_id), mut content)) in
            pairs.into_iter().zip(self.pages).enumerate()
        {
            // Draw page footer.
            let footer_y = 26.0;
            content.save_state();
            content.set_stroke_rgb(RULE_GRAY.0, RULE_GRAY.1, RULE_GRAY.2);
            content.set_line_width(0.5);
            content.move_to(MARGIN_X, footer_y + 11.0);
            content.line_to(PAGE_W - MARGIN_X, footer_y + 11.0);
            content.stroke();

            content.set_fill_rgb(TEXT_MUTED.0, TEXT_MUTED.1, TEXT_MUTED.2);
            content.begin_text();
            content.set_font(FONT_REGULAR, 7.2);
            content.next_line(MARGIN_X, footer_y);
            content.show(Str(self.footer_left.as_bytes()));
            content.end_text();

            let right_str = format!("{}  |  Page {} of {}", self.footer_right, idx + 1, total_pages);
            let approx_w = right_str.len() as f32 * 7.2 * 0.52;
            let rx = (PAGE_W - MARGIN_X - approx_w).max(MARGIN_X + 220.0);
            content.begin_text();
            content.set_font(FONT_REGULAR, 7.2);
            content.next_line(rx, footer_y);
            content.show(Str(right_str.as_bytes()));
            content.end_text();
            content.restore_state();

            let mut page = pdf.page(page_id);
            page.parent(page_tree_id);
            page.media_box(Rect::new(0.0, 0.0, PAGE_W, PAGE_H));
            page.contents(content_id);
            let mut resources = page.resources();
            let mut fonts = resources.fonts();
            fonts.pair(FONT_REGULAR, font_reg_id);
            fonts.pair(FONT_BOLD, font_bold_id);
            fonts.pair(FONT_MONO, font_mono_id);
            fonts.finish();
            resources.finish();
            page.finish();

            pdf.stream(content_id, &content.finish());
        }

        pdf.finish()
    }
}

pub fn render_work_order_pdf(data: &Value) -> Vec<u8> {
    let wo_num = str_field(
        data,
        "work_order_number",
        &format!("WO-{}", chrono::Utc::now().format("%Y%m%d")),
    );
    let date = str_field(data, "date", &chrono::Utc::now().format("%Y-%m-%d").to_string());
    let armorer = str_field(data, "armorer_name", "Vault Armorer");
    let mask = data.get("maskSerials").and_then(|v| v.as_bool()).unwrap_or(false);

    let firearm = data.get("firearm").cloned().unwrap_or(Value::Null);
    let service = data.get("service_item").cloned().unwrap_or(Value::Null);

    let mut doc = PdfBuilder::new(
        "Generated locally by ArmoryVault (offline)",
        format!("Work Order {}", wo_num),
    );

    doc.add_document_header(
        "ARMORER WORK ORDER & SERVICE CERTIFICATE",
        "Firearm Maintenance, Parts Ledger & Inspection Record",
        &format!("{}  |  {}", wo_num, date),
    );

    doc.add_section_heading("FIREARM IDENTIFICATION");
    doc.add_kv_grid(
        &[
            ("MAKE", str_field(&firearm, "make", "N/A")),
            ("MODEL", str_field(&firearm, "model", "N/A")),
            ("CALIBER", str_field(&firearm, "caliber", "N/A")),
            (
                "SERIAL NUMBER",
                mask_serial(&str_field(&firearm, "serial_number", ""), mask),
            ),
        ],
        4,
    );
    doc.add_kv_grid(
        &[
            ("PLATFORM / TYPE", str_field(&firearm, "type", "Firearm")),
            ("ROUND COUNT", str_field(&firearm, "round_count", "0")),
            ("CONDITION", str_field(&firearm, "condition", "N/A")),
            ("ARMORER", armorer),
        ],
        4,
    );

    doc.add_section_heading("SERVICE PERFORMED");
    doc.add_kv_grid(
        &[
            ("TASK", str_field(&service, "task_name", "Scheduled Service")),
            ("CATEGORY", str_field(&service, "category", "Maintenance")),
            ("COMPLETED DATE", str_field(&service, "completed_date", &date)),
            ("SERVICE COST", format_money(num_field(&service, "cost"))),
        ],
        4,
    );
    let notes = str_field(&service, "notes", "");
    if !notes.is_empty() {
        doc.add_paragraph(
            &format!("Service Notes: {}", notes),
            8.5,
            FontStyle::Regular,
            TEXT_DARK,
        );
    }

    if let Some(parts) = data.get("parts_replaced").and_then(|v| v.as_array()) {
        if !parts.is_empty() {
            doc.add_section_heading("PARTS REPLACED / INSTALLED");
            let rows: Vec<Vec<String>> = parts
                .iter()
                .map(|p| {
                    vec![
                        str_field(p, "name", "Part"),
                        str_field(p, "part_number", "-"),
                        str_field(p, "manufacturer", "OEM"),
                        format_money(num_field(p, "cost")),
                    ]
                })
                .collect();
            doc.add_table(
                &["Part Description", "Part #", "Manufacturer", "Cost"],
                &[3.2, 1.4, 1.8, 1.0],
                &rows,
            );
        }
    }

    if let Some(specs) = data.get("torque_specs").and_then(|v| v.as_array()) {
        if !specs.is_empty() {
            doc.add_section_heading("OPTIC & MOUNT TORQUE VERIFICATION");
            let rows: Vec<Vec<String>> = specs
                .iter()
                .map(|s| {
                    vec![
                        str_field(s, "component", "Mount"),
                        format!("{} in-lb", str_field(s, "torque_in_lb", "15")),
                        str_field(s, "threadlocker", "None"),
                        str_field(s, "status", "VERIFIED"),
                    ]
                })
                .collect();
            doc.add_table(
                &["Component", "Torque Spec", "Threadlocker", "Status"],
                &[2.8, 1.3, 1.9, 1.2],
                &rows,
            );
        }
    }

    if let Some(checks) = data.get("inspection_checks").and_then(|v| v.as_array()) {
        if !checks.is_empty() {
            doc.add_section_heading("SAFETY & FUNCTION INSPECTION CHECKLIST");
            let rows: Vec<Vec<String>> = checks
                .iter()
                .map(|c| {
                    vec![
                        str_field(c, "check", "Inspection Item"),
                        str_field(c, "result", "PASSED"),
                    ]
                })
                .collect();
            doc.add_table(&["Inspection Point", "Result / Notes"], &[2.6, 4.4], &rows);
        }
    }

    doc.add_signature_block(&["Armorer Signature", "Date Verified", "Owner Acknowledgment"]);
    doc.finish()
}

pub fn render_armory_binder_pdf(data: &Value) -> Vec<u8> {
    let date = str_field(data, "date", &chrono::Utc::now().format("%Y-%m-%d").to_string());
    let owner = str_field(data, "owner_name", "ArmoryVault Holder");
    let mask = data.get("maskSerials").and_then(|v| v.as_bool()).unwrap_or(false);

    let firearms = data
        .get("firearms")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let accessories = data
        .get("accessories")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let ammo_list = data
        .get("ammo")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let nfa_items = data
        .get("nfa_items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let acc_unit_value = |a: &Value| -> f64 {
        let v = num_field(a, "value");
        if v > 0.0 {
            v
        } else {
            num_field(a, "purchase_price")
        }
    };

    let total_val_display = if let Some(s) = data.get("total_valuation").and_then(|v| v.as_str()) {
        if s.starts_with('$') {
            s.to_string()
        } else {
            format!("${}", s)
        }
    } else if let Some(n) = data.get("totalValue").and_then(|v| v.as_f64()) {
        format_money(n)
    } else {
        let sum: f64 = firearms.iter().map(|f| num_field(f, "purchase_price")).sum::<f64>()
            + accessories
                .iter()
                .map(|a| acc_unit_value(a) * num_field(a, "quantity").max(1.0))
                .sum::<f64>();
        format_money(sum)
    };

    let firearms_count = data
        .get("firearms_count")
        .and_then(|v| v.as_u64())
        .unwrap_or(firearms.len() as u64);
    let computed_rounds: u64 = ammo_list
        .iter()
        .map(|a| {
            let c = num_field(a, "count");
            let r = if c > 0.0 { c } else { num_field(a, "quantity") };
            r.max(0.0) as u64
        })
        .sum();
    let ammo_rounds = data
        .get("ammo_rounds")
        .and_then(|v| v.as_u64())
        .unwrap_or(computed_rounds);
    let acc_count = data
        .get("accessories_count")
        .and_then(|v| v.as_u64())
        .unwrap_or(accessories.len() as u64);

    let mut doc = PdfBuilder::new(
        "ArmoryVault Offline Appraisal & Insurance Ledger",
        format!("Generated {}", date),
    );

    doc.add_document_header(
        "ARMORY INVENTORY & INSURANCE APPRAISAL BINDER",
        "Personal Property Valuation, Serial Registry & Coverage Documentation",
        &date,
    );

    doc.add_section_heading("PORTFOLIO SUMMARY");
    doc.add_kv_grid(
        &[
            ("RECORD HOLDER", owner),
            ("TOTAL APPRAISED VALUE", total_val_display),
            ("ACTIVE FIREARMS", firearms_count.to_string()),
            (
                "SERIAL NUMBERS",
                if mask {
                    "Masked (***-XXXX)".to_string()
                } else {
                    "Full Serial Numbers".to_string()
                },
            ),
        ],
        4,
    );
    doc.add_kv_grid(
        &[
            ("AMMUNITION ROUNDS", ammo_rounds.to_string()),
            ("ACCESSORIES & OPTICS", acc_count.to_string()),
            ("NFA REGISTERED ITEMS", nfa_items.len().to_string()),
            ("VALUATION DATE", date.clone()),
        ],
        4,
    );

    doc.add_section_heading("FIREARMS REGISTRY");
    let firearm_rows: Vec<Vec<String>> = firearms
        .iter()
        .map(|f| {
            let price = str_field(f, "purchase_price", "0.00");
            let price_fmt = if price.starts_with('$') {
                price
            } else {
                format!("${}", price)
            };
            vec![
                format!(
                    "{} {}",
                    str_field(f, "make", ""),
                    str_field(f, "model", "")
                )
                .trim()
                .to_string(),
                str_field(f, "caliber", "N/A"),
                mask_serial(&str_field(f, "serial_number", ""), mask),
                str_field(f, "condition", "N/A"),
                str_field(f, "purchase_date", "N/A"),
                price_fmt,
            ]
        })
        .collect();
    doc.add_table(
        &["Make & Model", "Caliber", "Serial Number", "Condition", "Acquired", "Value"],
        &[2.4, 1.1, 1.5, 1.0, 1.0, 1.0],
        &firearm_rows,
    );

    if !accessories.is_empty() {
        doc.add_section_heading("ACCESSORIES & OPTICS SCHEDULE");
        let acc_rows: Vec<Vec<String>> = accessories
            .iter()
            .map(|a| {
                let qty = num_field(a, "quantity").max(1.0);
                let unit = acc_unit_value(a);
                let category = {
                    let t = str_field(a, "type", "");
                    if !t.is_empty() {
                        t
                    } else {
                        str_field(a, "category", "General")
                    }
                };
                vec![
                    str_field(a, "name", "Accessory"),
                    category,
                    mask_serial(&str_field(a, "serial_number", ""), mask),
                    format!("{}", qty as u64),
                    format_money(unit * qty),
                ]
            })
            .collect();
        doc.add_table(
            &["Item Name", "Category", "Serial #", "Qty", "Total Value"],
            &[2.7, 1.5, 1.5, 0.6, 1.2],
            &acc_rows,
        );
    }

    if !ammo_list.is_empty() {
        doc.add_section_heading("AMMUNITION INVENTORY");
        let ammo_rows: Vec<Vec<String>> = ammo_list
            .iter()
            .map(|a| {
                let rounds = {
                    let c = num_field(a, "count");
                    if c > 0.0 {
                        c
                    } else {
                        num_field(a, "quantity")
                    }
                };
                let grain = str_field(a, "grain", "");
                let bullet = {
                    let b = str_field(a, "bulletType", "");
                    if !b.is_empty() {
                        b
                    } else {
                        str_field(a, "bullet_type", "")
                    }
                };
                let load_desc = match (grain.is_empty(), bullet.is_empty()) {
                    (false, false) => format!("{} gr {}", grain, bullet),
                    (false, true) => format!("{} gr", grain),
                    (true, false) => bullet,
                    (true, true) => "N/A".to_string(),
                };
                vec![
                    str_field(a, "caliber", "N/A"),
                    str_field(a, "brand", "N/A"),
                    load_desc,
                    format!("{}", rounds.max(0.0) as u64),
                ]
            })
            .collect();
        doc.add_table(
            &["Caliber", "Brand", "Load / Bullet", "Rounds"],
            &[1.8, 2.0, 2.2, 1.0],
            &ammo_rows,
        );
    }

    if !nfa_items.is_empty() {
        doc.add_section_heading("NFA REGISTERED ITEMS");
        let nfa_rows: Vec<Vec<String>> = nfa_items
            .iter()
            .map(|n| {
                vec![
                    str_field(n, "name", "NFA Item"),
                    str_field(n, "type", "NFA"),
                    mask_serial(&str_field(n, "serial", ""), mask),
                    format_money(num_field(n, "value")),
                ]
            })
            .collect();
        doc.add_table(
            &["Item", "NFA Classification", "Serial Number", "Value"],
            &[2.8, 1.8, 1.8, 1.2],
            &nfa_rows,
        );
    }

    doc.add_paragraph(
        "Notice: Values reflect owner-recorded purchase prices or estimates for personal insurance and recordkeeping purposes. Retain encrypted backups and supporting receipts separately.",
        7.8,
        FontStyle::Regular,
        TEXT_MUTED,
    );

    doc.finish()
}

pub fn render_bill_of_sale_pdf(data: &Value) -> Vec<u8> {
    let date = str_field(
        data,
        "sold_date",
        &str_field(data, "date", &chrono::Utc::now().format("%Y-%m-%d").to_string()),
    );
    let doc_id = str_field(
        data,
        "doc_id",
        &format!("AV-BOS-{}", chrono::Utc::now().format("%Y%m%d")),
    );
    let price = format_money(num_field(data, "sold_price"));

    let mut doc = PdfBuilder::new(
        "Generated locally by ArmoryVault  |  Not legal advice  |  Retain for personal records",
        format!("Ref {}", doc_id),
    );

    doc.add_document_header(
        "FIREARM BILL OF SALE & TRANSFER RECORD",
        "Private Party Firearm Sale Receipt & Disposition Documentation",
        &format!("{}  |  {}", doc_id, date),
    );

    doc.add_section_heading("TRANSACTION SUMMARY");
    doc.add_kv_grid(
        &[
            ("DATE OF TRANSFER", date.clone()),
            ("SALE PRICE", price),
            ("DOCUMENT REF", doc_id),
        ],
        3,
    );

    doc.add_section_heading("FIREARM DESCRIPTION");
    doc.add_kv_grid(
        &[
            ("MAKE / MANUFACTURER", str_field(data, "make", "N/A")),
            ("MODEL", str_field(data, "model", "N/A")),
            ("CALIBER / GAUGE", str_field(data, "caliber", "N/A")),
        ],
        3,
    );
    doc.add_kv_grid(
        &[
            ("SERIAL NUMBER", str_field(data, "serial_number", "N/A")),
            ("FIREARM TYPE", str_field(data, "firearm_type", "Firearm")),
            ("CONDITION", str_field(data, "condition", "As-Is")),
        ],
        3,
    );

    doc.add_section_heading("SELLER & BUYER INFORMATION");
    doc.add_kv_grid(
        &[
            ("SELLER FULL NAME", str_field(data, "seller_name", "")),
            ("BUYER / TRANSFEREE FULL NAME", str_field(data, "sold_to_name", "")),
        ],
        2,
    );
    doc.add_kv_grid(
        &[
            ("SELLER ADDRESS / ID / FFL", str_field(data, "seller_address", "")),
            ("BUYER ADDRESS / ID / FFL", str_field(data, "buyer_address", "")),
        ],
        2,
    );

    let notes = str_field(data, "sale_notes", "");
    if !notes.is_empty() {
        doc.add_section_heading("TRANSFER NOTES & INCLUDED ITEMS");
        doc.add_paragraph(&notes, 8.8, FontStyle::Regular, TEXT_DARK);
    }

    doc.add_section_heading("DISCLOSURES & CERTIFICATION");
    doc.add_paragraph(
        "The Seller certifies lawful ownership of the firearm described above and transfers all right, title, and interest to the Buyer as-is with no express or implied warranties unless stated in writing above. Both parties affirm that they are legally eligible to transfer and receive this firearm in full compliance with all applicable federal (18 U.S.C. Sec. 922), state, and local laws.",
        8.2,
        FontStyle::Regular,
        TEXT_DARK,
    );

    doc.add_signature_block(&["Seller Signature & Date", "Buyer Signature & Date"]);
    doc.add_signature_block(&["Witness Signature (Optional)", "Date"]);

    doc.finish()
}

fn save_pdf_dialog(title: &str, default_name: &str, pdf_bytes: &[u8]) -> Result<Option<String>, String> {
    let picked = rfd::FileDialog::new()
        .set_title(title)
        .set_file_name(default_name)
        .add_filter("PDF Documents (*.pdf)", &["pdf"])
        .save_file();

    let Some(output_path) = picked else {
        return Ok(None);
    };

    let final_path = if output_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
    {
        output_path
    } else {
        output_path.with_extension("pdf")
    };

    std::fs::write(&final_path, pdf_bytes).map_err(|e| format!("Failed saving PDF: {}", e))?;
    Ok(Some(final_path.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn generate_work_order(data: Value) -> Result<Option<String>, String> {
    let wo_num = str_field(
        &data,
        "work_order_number",
        &format!("WO-{}", chrono::Utc::now().format("%Y%m%d-%H%M%S")),
    );
    let default_filename = format!("Armorer_Work_Order_{}.pdf", wo_num);
    let pdf_bytes = render_work_order_pdf(&data);
    save_pdf_dialog(
        "Export Armorer Work Order & Service Certificate",
        &default_filename,
        &pdf_bytes,
    )
}

#[tauri::command]
pub async fn generate_armory_binder(data: Value) -> Result<Option<String>, String> {
    let date_str = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let default_filename = format!("Armory_Insurance_Appraisal_{}.pdf", date_str);
    let pdf_bytes = render_armory_binder_pdf(&data);
    save_pdf_dialog(
        "Export Armory Insurance Appraisal & Inventory Binder",
        &default_filename,
        &pdf_bytes,
    )
}

#[tauri::command]
pub async fn generate_insurance_report(data: Value) -> Result<Option<String>, String> {
    generate_armory_binder(data).await
}

#[tauri::command]
pub async fn generate_bill_of_sale(data: Value) -> Result<Option<String>, String> {
    let make = str_field(&data, "make", "Firearm");
    let model = str_field(&data, "model", "Transfer");
    let safe: String = format!("{}_{}", make, model)
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    let default_filename = format!("Bill_of_Sale_{}.pdf", safe);
    let pdf_bytes = render_bill_of_sale_pdf(&data);
    save_pdf_dialog("Export Firearm Bill of Sale", &default_filename, &pdf_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_native_pdf_work_order_validity() {
        let data = json!({
            "work_order_number": "WO-20261128-101",
            "date": "2026-11-28",
            "maskSerials": true,
            "firearm": {
                "make": "Glock",
                "model": "19 Gen 5",
                "caliber": "9mm",
                "serial_number": "ABCD9876",
                "round_count": 1200
            },
            "service_item": {
                "task_name": "Recoil Spring Replacement",
                "category": "Preventive",
                "cost": 19.95,
                "notes": "Replaced factory recoil spring assembly."
            },
            "inspection_checks": [
                { "check": "Trigger Safety", "result": "PASSED" }
            ]
        });

        let pdf = render_work_order_pdf(&data);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1."));
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("ARMORER WORK ORDER"));
        assert!(text.contains("***-9876"));
        assert!(!text.contains("ABCD9876"));
        assert!(!text.contains("ArmsTrader"));
    }

    #[test]
    fn test_native_pdf_armory_binder_multipage_and_masking() {
        let firearms: Vec<Value> = (1..=45)
            .map(|i| {
                json!({
                    "make": "Maker",
                    "model": format!("Model {}", i),
                    "caliber": "9mm",
                    "serial_number": format!("SN0000{:04}", i),
                    "condition": "Excellent",
                    "purchase_date": "2026-01-15",
                    "purchase_price": "599.00"
                })
            })
            .collect();

        let data = json!({
            "date": "2026-11-28",
            "maskSerials": true,
            "owner_name": "Vault Owner",
            "total_valuation": "26,955.00",
            "firearms_count": 45,
            "firearms": firearms,
            "accessories": [
                { "name": "Trijicon SRO", "category": "Optic", "purchase_price": 549.00, "quantity": 1 }
            ],
            "ammo": [
                { "brand": "Federal", "caliber": "9mm", "grain": 124, "bulletType": "FMJ", "count": 1500 }
            ]
        });

        let pdf = render_armory_binder_pdf(&data);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1."));
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("Page 2 of"));
        assert!(text.contains("***-0045"));
        assert!(!text.contains("SN00000045"));
        assert!(text.contains("Optic"));
        assert!(text.contains("$549.00"));
        assert!(text.contains("AMMUNITION INVENTORY"));
        assert!(text.contains("1500"));
    }

    #[test]
    fn test_native_pdf_bill_of_sale() {
        let data = json!({
            "make": "CZ",
            "model": "75 SP-01",
            "caliber": "9mm",
            "serial_number": "CZ123456",
            "firearm_type": "Handgun",
            "sold_date": "2026-11-28",
            "sold_price": 725.00,
            "sold_to_name": "Jane Doe",
            "sale_notes": "Includes two 18-round magazines and factory case."
        });

        let pdf = render_bill_of_sale_pdf(&data);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1."));
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("FIREARM BILL OF SALE"));
        assert!(text.contains("$725.00"));
        assert!(text.contains("ArmoryVault"));
        assert!(!text.contains("ArmsTrader"));
    }
}
