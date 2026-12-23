//! Draws the ESC/POS bytes the plugin generates as an SVG ticket, for the previews in
//! `docs/examples`. It reads the same bytes a printer receives, so a preview shows what
//! the plugin really sends (a table cell style that is ignored is not drawn either).
//!
//! It only understands the commands this plugin emits, and it is an approximation:
//! fonts, spacing and some codes differ from printer to printer. Codes it cannot draw
//! (PDF417, DataMatrix, Aztec…) and NV logos appear as labelled boxes.

use base64::Engine;
use encoding_rs::Encoding;
use std::fmt::Write as _;
use unicode_width::UnicodeWidthChar;

/// Space around the paper, in dots.
const MARGIN: u32 = 16;
/// Default line spacing (`ESC 2`), in dots.
const DEFAULT_LINE_SPACING: u32 = 30;
/// Default tab stops every 8 characters, as on Epson printers.
const DEFAULT_TAB: u32 = 8;
const FONT_FAMILY: &str = "DejaVu Sans Mono, Menlo, Consolas, Liberation Mono, monospace";

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Style {
    bold: bool,
    double_strike: bool,
    underline: bool,
    italic: bool,
    invert: bool,
    font_b: bool,
    double_width: bool,
    double_height: bool,
}

impl Style {
    const DEFAULT: Style = Style {
        bold: false,
        double_strike: false,
        underline: false,
        italic: false,
        invert: false,
        font_b: false,
        double_width: false,
        double_height: false,
    };

    fn cell(&self) -> (u32, u32) {
        let (w, h) = if self.font_b { (9, 17) } else { (12, 24) };
        (
            w * if self.double_width { 2 } else { 1 },
            h * if self.double_height { 2 } else { 1 },
        )
    }
}

/// A character waiting on the current line.
struct Glyph {
    ch: char,
    x: u32,
    cells: u32,
    style: Style,
}

/// Something already placed on the paper.
enum Mark {
    /// A run of characters with one style. Each character has its own position, so
    /// the columns stay where the printer puts them whatever font the viewer uses.
    Text {
        x: u32,
        baseline: u32,
        width: u32,
        cell_width: u32,
        height: u32,
        chars: Vec<(char, u32)>,
        style: Style,
    },
    /// Black rectangles, as (x, y, w, h).
    Rects(Vec<(u32, u32, u32, u32)>),
    Raster {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        png: String,
    },
    /// A box with a label, for codes the preview cannot draw.
    Placeholder {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        label: String,
        warning: bool,
    },
    Cut {
        y: u32,
    },
}

struct Printer<'a> {
    paper_width: u32,
    encoding: Option<&'static Encoding>,
    y: u32,
    style: Style,
    align: Align,
    line_spacing: u32,
    char_spacing: u32,
    left_margin: u32,
    area_width: u32,
    tabs: Vec<u32>,
    pending: Vec<u8>,
    line: Vec<Glyph>,
    cursor: u32,
    barcode_height: u32,
    barcode_width: u32,
    hri: u8,
    qr_module: u32,
    qr_ec: qrcode::EcLevel,
    qr_data: Vec<u8>,
    marks: Vec<Mark>,
    notes: Vec<String>,
    bytes: &'a [u8],
    pos: usize,
}

/// Renders a print job's bytes as an SVG document.
pub fn render_svg(bytes: &[u8], paper_width: u32, encoding: Option<&'static Encoding>) -> String {
    let mut printer = Printer::new(bytes, paper_width, encoding);
    printer.run();
    printer.svg()
}

impl<'a> Printer<'a> {
    fn new(bytes: &'a [u8], paper_width: u32, encoding: Option<&'static Encoding>) -> Self {
        Self {
            paper_width,
            encoding,
            y: 8,
            style: Style::DEFAULT,
            align: Align::Left,
            line_spacing: DEFAULT_LINE_SPACING,
            char_spacing: 0,
            left_margin: 0,
            area_width: paper_width,
            tabs: Vec::new(),
            pending: Vec::new(),
            line: Vec::new(),
            cursor: 0,
            barcode_height: 162,
            barcode_width: 3,
            hri: 0,
            qr_module: 3,
            qr_ec: qrcode::EcLevel::L,
            qr_data: Vec::new(),
            marks: Vec::new(),
            notes: Vec::new(),
            bytes,
            pos: 0,
        }
    }

    fn next(&mut self) -> u8 {
        let b = self.bytes.get(self.pos).copied().unwrap_or(0);
        self.pos += 1;
        b
    }

    fn take(&mut self, n: usize) -> &'a [u8] {
        let start = self.pos.min(self.bytes.len());
        let end = (self.pos + n).min(self.bytes.len());
        self.pos += n;
        &self.bytes[start..end]
    }

    fn word(&mut self) -> u32 {
        let lo = u32::from(self.next());
        let hi = u32::from(self.next());
        lo | (hi << 8)
    }

    fn note(&mut self, note: String) {
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    fn reset(&mut self) {
        self.flush_text();
        self.style = Style::DEFAULT;
        self.align = Align::Left;
        self.line_spacing = DEFAULT_LINE_SPACING;
        self.char_spacing = 0;
        self.left_margin = 0;
        self.area_width = self.paper_width;
        self.tabs.clear();
    }

    fn run(&mut self) {
        while self.pos < self.bytes.len() {
            match self.next() {
                0x0A => self.line_feed(),
                0x09 => self.tab(),
                0x1B => self.esc(),
                0x1D => self.gs(),
                0x1C => self.fs(),
                byte => self.pending.push(byte),
            }
        }
        if !self.pending.is_empty() || !self.line.is_empty() {
            self.line_feed();
        }
    }

    fn esc(&mut self) {
        let command = self.next();
        // Every command except these acts on the text that follows it.
        self.flush_text();
        match command {
            b'@' => self.reset(),
            b't' => {
                self.next();
            }
            b'!' => {
                // ESC ! sets the font, bold, size and underline at once, so it also
                // turns off the bold and underline set before it, as on a printer.
                let n = self.next();
                self.style.font_b = n & 0x01 != 0;
                self.style.bold = n & 0x08 != 0;
                self.style.double_height = n & 0x10 != 0;
                self.style.double_width = n & 0x20 != 0;
                self.style.underline = n & 0x80 != 0;
            }
            b'E' => self.style.bold = self.next() & 1 != 0,
            b'G' => self.style.double_strike = self.next() & 1 != 0,
            b'-' => self.style.underline = self.next() != 0,
            b'4' => self.style.italic = true,
            b'5' => self.style.italic = false,
            b'M' => self.style.font_b = self.next() != 0,
            b'a' => {
                self.align = match self.next() {
                    1 | b'1' => Align::Center,
                    2 | b'2' => Align::Right,
                    _ => Align::Left,
                }
            }
            b'V' => {
                if self.next() != 0 {
                    self.note("Rotated text is shown upright".into());
                }
            }
            b'{' => {
                if self.next() != 0 {
                    self.note("Upside-down text is shown upright".into());
                }
            }
            b'd' => {
                let n = u32::from(self.next());
                self.end_line();
                self.y += n * self.line_spacing;
            }
            b'J' => {
                let n = u32::from(self.next());
                self.end_line();
                self.y += n;
            }
            b'3' => self.line_spacing = u32::from(self.next()),
            b'2' => self.line_spacing = DEFAULT_LINE_SPACING,
            b' ' => self.char_spacing = u32::from(self.next()),
            b'$' => {
                let x = self.word();
                self.cursor = x.min(self.area_width);
            }
            b'D' => {
                self.tabs.clear();
                loop {
                    match self.next() {
                        0 => break,
                        n => self.tabs.push(u32::from(n)),
                    }
                }
            }
            b'p' => {
                let pin = if self.next() == 1 { 5 } else { 2 };
                self.take(2);
                self.note(format!("Opens the cash drawer (pin {pin})"));
            }
            b'B' => {
                let times = self.next();
                self.next();
                self.note(beeps(times));
            }
            b'(' => {
                let kind = self.next();
                let len = self.word() as usize;
                let params = self.take(len);
                if kind == b'A' {
                    let times = params.get(1).copied().unwrap_or(1);
                    self.note(beeps(times));
                }
            }
            _ => {}
        }
    }

    fn gs(&mut self) {
        let command = self.next();
        self.flush_text();
        match command {
            b'B' => self.style.invert = self.next() != 0,
            b'!' => {
                let n = self.next();
                self.style.double_width = n & 0xF0 != 0;
                self.style.double_height = n & 0x0F != 0;
            }
            b'V' => {
                let mode = self.next();
                // With a feed (function B), `n` is in motion units, about a dot each.
                let feed = if mode >= 65 {
                    u32::from(self.next())
                } else {
                    0
                };
                self.end_line();
                self.y += 10 + feed;
                self.marks.push(Mark::Cut { y: self.y });
                self.y += 14;
            }
            b'h' => self.barcode_height = u32::from(self.next()),
            b'w' => self.barcode_width = u32::from(self.next()),
            b'H' => self.hri = self.next(),
            b'L' => self.left_margin = self.word(),
            b'W' => self.area_width = self.word(),
            b'k' => self.barcode(),
            b'(' => {
                if self.next() == b'k' {
                    self.code_2d();
                } else {
                    let len = self.word() as usize;
                    self.take(len);
                }
            }
            b'v' => self.raster(),
            _ => {}
        }
    }

    fn fs(&mut self) {
        let command = self.next();
        self.flush_text();
        match command {
            b'p' => {
                let key = self.next();
                self.next();
                self.end_line();
                let (width, height) = (self.content_width().min(300), 90);
                let x = self.aligned_x(width);
                self.marks.push(Mark::Placeholder {
                    x,
                    y: self.y,
                    width,
                    height,
                    label: format!("Logo stored in the printer (key {key})"),
                    warning: false,
                });
                self.y += height;
            }
            b'q' => {
                let count = self.next();
                for _ in 0..count {
                    let width = self.word() as usize;
                    let height = self.word() as usize;
                    self.take(width * height * 8);
                }
                self.note("Stores a logo in the printer's memory".into());
            }
            _ => {}
        }
    }

    // ── Text ────────────────────────────────────────────────────────────────

    fn content_width(&self) -> u32 {
        self.area_width
            .min(self.paper_width.saturating_sub(self.left_margin))
    }

    /// Turns the bytes received since the last command into characters on the line.
    fn flush_text(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let bytes = std::mem::take(&mut self.pending);
        let text: String = match self.encoding {
            Some(encoding) => encoding.decode_without_bom_handling(&bytes).0.into_owned(),
            // Without a known encoding the printer prints these bytes with its own code
            // page, so they are shown as unknown characters.
            None => bytes
                .iter()
                .map(|&b| if b.is_ascii() { b as char } else { '\u{FFFD}' })
                .collect(),
        };
        for ch in text.chars() {
            if ch.is_control() {
                continue;
            }
            let cells = ch.width().unwrap_or(1).max(1) as u32;
            let (cell_width, _) = self.style.cell();
            let spacing = self.char_spacing * if self.style.double_width { 2 } else { 1 };
            let advance = cells * cell_width + spacing;
            if self.cursor + cells * cell_width > self.content_width() {
                // The printer wraps when the line is full.
                self.line_feed();
            }
            self.line.push(Glyph {
                ch,
                x: self.cursor,
                cells,
                style: self.style,
            });
            self.cursor += advance;
        }
    }

    fn tab(&mut self) {
        self.flush_text();
        let (cell_width, _) = self.style.cell();
        let column = self.cursor / cell_width.max(1);
        let next = if self.tabs.is_empty() {
            Some((column / DEFAULT_TAB + 1) * DEFAULT_TAB)
        } else {
            self.tabs.iter().copied().find(|&t| t > column)
        };
        if let Some(next) = next {
            self.cursor = (next * cell_width).min(self.content_width());
        }
    }

    fn aligned_x(&self, width: u32) -> u32 {
        let free = self.content_width().saturating_sub(width);
        self.left_margin
            + match self.align {
                Align::Left => 0,
                Align::Center => free / 2,
                Align::Right => free,
            }
    }

    /// Prints the current line, if it has anything, without feeding an empty one.
    fn end_line(&mut self) {
        self.flush_text();
        if !self.line.is_empty() {
            self.line_feed();
        }
    }

    fn line_feed(&mut self) {
        self.flush_text();
        let glyphs = std::mem::take(&mut self.line);
        self.cursor = 0;
        if glyphs.is_empty() {
            self.y += self.line_spacing;
            return;
        }

        let height = glyphs.iter().map(|g| g.style.cell().1).max().unwrap_or(24);
        let end = glyphs
            .iter()
            .map(|g| g.x + g.cells * g.style.cell().0)
            .max()
            .unwrap_or(0);
        let offset = self.aligned_x(end);

        let mut i = 0;
        while i < glyphs.len() {
            let first = &glyphs[i];
            let (cell_width, glyph_height) = first.style.cell();
            let mut chars = Vec::new();
            let mut width = 0;
            let mut j = i;
            while j < glyphs.len() && glyphs[j].style == first.style {
                let glyph = &glyphs[j];
                chars.push((glyph.ch, glyph.x - first.x));
                width = glyph.x + glyph.cells * cell_width - first.x;
                j += 1;
            }
            self.marks.push(Mark::Text {
                x: offset + first.x,
                baseline: self.y + height - glyph_height / 5,
                width,
                cell_width,
                height: glyph_height,
                chars,
                style: first.style,
            });
            i = j;
        }
        self.y += height.max(self.line_spacing);
    }

    // ── Codes and images ───────────────────────────────────────────────────

    fn hri_text(&mut self, text: &str, x: u32, width: u32, above: bool) {
        let chars: Vec<(char, u32)> = text
            .chars()
            .enumerate()
            .map(|(i, ch)| (ch, i as u32 * 12))
            .collect();
        let text_width = chars.len() as u32 * 12;
        let start = x + width.saturating_sub(text_width) / 2;
        let y = if above { self.y } else { self.y + 4 };
        self.marks.push(Mark::Text {
            x: start,
            baseline: y + 20,
            width: text_width,
            cell_width: 12,
            height: 24,
            chars,
            style: Style::DEFAULT,
        });
        self.y = y + 24;
    }

    fn barcode(&mut self) {
        let kind = self.next();
        let data = if kind >= 65 {
            let len = usize::from(self.next());
            self.take(len).to_vec()
        } else {
            let mut data = Vec::new();
            loop {
                match self.next() {
                    0 => break,
                    b => data.push(b),
                }
            }
            data
        };
        let data = String::from_utf8_lossy(&data).into_owned();
        self.end_line();

        let modules = barcode_modules(kind, &data);
        let module = self.barcode_width.max(1);
        let height = self.barcode_height.max(1);
        let hri_above = self.hri == 1 || self.hri == 3;
        let hri_below = self.hri == 2 || self.hri == 3;

        match modules {
            Ok(modules) if modules.len() as u32 * module <= self.content_width() => {
                let width = modules.len() as u32 * module;
                let x = self.aligned_x(width);
                if hri_above {
                    self.hri_text(&data, x, width, true);
                }
                let mut rects = Vec::new();
                let mut i = 0;
                while i < modules.len() {
                    if modules[i] == 1 {
                        let start = i;
                        while i < modules.len() && modules[i] == 1 {
                            i += 1;
                        }
                        rects.push((
                            x + start as u32 * module,
                            self.y,
                            (i - start) as u32 * module,
                            height,
                        ));
                    } else {
                        i += 1;
                    }
                }
                self.marks.push(Mark::Rects(rects));
                self.y += height;
                if hri_below {
                    self.hri_text(&data, x, width, false);
                }
            }
            Ok(modules) => {
                let width = self.content_width();
                self.marks.push(Mark::Placeholder {
                    x: self.left_margin,
                    y: self.y,
                    width,
                    height: height.min(80),
                    label: format!(
                        "Barcode too wide: {} dots on {} — most printers skip it",
                        modules.len() as u32 * module,
                        width
                    ),
                    warning: true,
                });
                self.y += height.min(80);
            }
            Err(name) => {
                let width = self.content_width().min(320);
                let x = self.aligned_x(width);
                self.marks.push(Mark::Placeholder {
                    x,
                    y: self.y,
                    width,
                    height: height.min(80),
                    label: format!("{name}: {data}"),
                    warning: false,
                });
                self.y += height.min(80);
            }
        }
    }

    fn code_2d(&mut self) {
        let len = self.word() as usize;
        let params = self.take(len);
        let (Some(&cn), Some(&function)) = (params.first(), params.get(1)) else {
            return;
        };
        match (cn, function) {
            (49, 67) => self.qr_module = u32::from(params.get(2).copied().unwrap_or(3)),
            (49, 69) => {
                self.qr_ec = match params.get(2).copied().unwrap_or(48) {
                    49 => qrcode::EcLevel::M,
                    50 => qrcode::EcLevel::Q,
                    51 => qrcode::EcLevel::H,
                    _ => qrcode::EcLevel::L,
                }
            }
            (49, 80) => self.qr_data = params.get(3..).unwrap_or_default().to_vec(),
            (49, 81) => self.qr(),
            (_, 81) => {
                let name = match cn {
                    48 => "PDF417",
                    50 => "MaxiCode",
                    51 => "GS1 DataBar",
                    52 => "Composite",
                    53 => "Aztec",
                    54 => "DataMatrix",
                    _ => "2D code",
                };
                self.end_line();
                let (width, height) = if cn == 48 { (300, 90) } else { (140, 140) };
                let width = width.min(self.content_width());
                let x = self.aligned_x(width);
                self.marks.push(Mark::Placeholder {
                    x,
                    y: self.y,
                    width,
                    height,
                    label: name.to_string(),
                    warning: false,
                });
                self.y += height;
            }
            _ => {}
        }
    }

    fn qr(&mut self) {
        self.end_line();
        let Ok(code) = qrcode::QrCode::with_error_correction_level(&self.qr_data, self.qr_ec)
        else {
            return;
        };
        let size = code.width() as u32;
        let module = self.qr_module.max(1);
        let width = size * module;
        let x = self.aligned_x(width);
        let colors = code.to_colors();
        let mut rects = Vec::new();
        for row in 0..size {
            let mut col = 0;
            while col < size {
                if colors[(row * size + col) as usize] == qrcode::Color::Dark {
                    let start = col;
                    while col < size && colors[(row * size + col) as usize] == qrcode::Color::Dark {
                        col += 1;
                    }
                    rects.push((
                        x + start * module,
                        self.y + row * module,
                        (col - start) * module,
                        module,
                    ));
                } else {
                    col += 1;
                }
            }
        }
        self.marks.push(Mark::Rects(rects));
        self.y += width;
    }

    fn raster(&mut self) {
        let _zero = self.next();
        let mode = self.next();
        let row_bytes = self.word();
        let rows = self.word();
        let data = self.take((row_bytes * rows) as usize);
        self.end_line();

        let width = row_bytes * 8;
        let mut image = image::GrayImage::from_pixel(width, rows, image::Luma([255]));
        for (i, byte) in data.iter().enumerate() {
            for bit in 0..8 {
                if byte & (0x80 >> bit) != 0 {
                    let i = i as u32;
                    image.put_pixel((i % row_bytes) * 8 + bit, i / row_bytes, image::Luma([0]));
                }
            }
        }
        let mut png = Vec::new();
        if image
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .is_err()
        {
            return;
        }
        let scale_x = if mode & 1 != 0 { 2 } else { 1 };
        let scale_y = if mode & 2 != 0 { 2 } else { 1 };
        let (width, height) = (width * scale_x, rows * scale_y);
        let x = self.aligned_x(width);
        self.marks.push(Mark::Raster {
            x,
            y: self.y,
            width,
            height,
            png: base64::engine::general_purpose::STANDARD.encode(png),
        });
        self.y += height;
    }

    // ── Output ──────────────────────────────────────────────────────────────

    fn svg(&self) -> String {
        let paper_height = self.y + 24;
        let notes_height = if self.notes.is_empty() {
            0
        } else {
            12 + 22 * self.notes.len() as u32
        };
        let width = self.paper_width + 2 * MARGIN;
        let height = paper_height + 2 * MARGIN + notes_height;
        let mut out = String::new();
        let _ = writeln!(
            out,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" font-family="{FONT_FAMILY}">"##
        );

        // The paper, with a torn bottom edge.
        let (left, right, bottom) = (MARGIN, MARGIN + self.paper_width, MARGIN + paper_height);
        let mut edge = String::new();
        let mut x = right;
        let mut down = true;
        while x > left {
            let step = 12.min(x - left);
            x -= step;
            let _ = write!(edge, " L{x} {}", if down { bottom } else { bottom - 6 });
            down = !down;
        }
        let _ = writeln!(
            out,
            r##"<path d="M{left} {MARGIN} H{right} V{} {edge} Z" fill="#ffffff" stroke="#d0d0d0" stroke-width="1.5"/>"##,
            bottom - 6
        );

        for mark in &self.marks {
            match mark {
                Mark::Text {
                    x,
                    baseline,
                    width,
                    cell_width,
                    height,
                    chars,
                    style,
                } => {
                    let (x, baseline) = (x + MARGIN, baseline + MARGIN);
                    let fill = if style.invert {
                        let _ = writeln!(
                            out,
                            r##"<rect x="{x}" y="{}" width="{width}" height="{}" fill="#111"/>"##,
                            baseline + height / 5 - height - 2,
                            height + 4
                        );
                        "#fff"
                    } else {
                        "#111"
                    };
                    if style.underline {
                        let _ = writeln!(
                            out,
                            r##"<rect x="{x}" y="{}" width="{width}" height="2" fill="{fill}"/>"##,
                            baseline + 3
                        );
                    }
                    if chars.iter().all(|(ch, _)| *ch == ' ') {
                        continue;
                    }
                    // Monospace fonts are about 0.6 em wide: squeeze or stretch them to
                    // the printer's cell, which is what double height and width do.
                    let font_size = *height as f32 * 0.9;
                    let scale = *cell_width as f32 / (0.6 * font_size);
                    let positions: Vec<String> = chars
                        .iter()
                        .map(|(_, offset)| format!("{:.1}", *offset as f32 / scale))
                        .collect();
                    let text: String = chars.iter().map(|(ch, _)| *ch).collect();
                    // Double strike looks like bold on paper.
                    let weight = if style.bold || style.double_strike {
                        r#" font-weight="700""#
                    } else {
                        ""
                    };
                    let italic = if style.italic {
                        r#" font-style="italic""#
                    } else {
                        ""
                    };
                    let _ = writeln!(
                        out,
                        r##"<text transform="translate({x} {baseline}) scale({scale:.3} 1)" x="{}" font-size="{font_size:.1}" fill="{fill}"{weight}{italic} xml:space="preserve">{}</text>"##,
                        positions.join(" "),
                        escape(&text)
                    );
                }
                Mark::Rects(rects) => {
                    let mut d = String::new();
                    for (x, y, w, h) in rects {
                        let _ = write!(d, "M{} {}h{w}v{h}h-{w}z", x + MARGIN, y + MARGIN);
                    }
                    let _ = writeln!(out, r##"<path d="{d}" fill="#111"/>"##);
                }
                Mark::Raster {
                    x,
                    y,
                    width,
                    height,
                    png,
                } => {
                    let _ = writeln!(
                        out,
                        r##"<image x="{}" y="{}" width="{width}" height="{height}" preserveAspectRatio="none" style="image-rendering:pixelated" href="data:image/png;base64,{png}"/>"##,
                        x + MARGIN,
                        y + MARGIN
                    );
                }
                Mark::Placeholder {
                    x,
                    y,
                    width,
                    height,
                    label,
                    warning,
                } => {
                    let color = if *warning { "#c62828" } else { "#888" };
                    let _ = writeln!(
                        out,
                        r##"<rect x="{}" y="{}" width="{width}" height="{height}" fill="none" stroke="{color}" stroke-width="2" stroke-dasharray="6 4"/>"##,
                        x + MARGIN,
                        y + MARGIN
                    );
                    let _ = writeln!(
                        out,
                        r##"<text x="{}" y="{}" font-size="16" text-anchor="middle" fill="{color}">{}</text>"##,
                        x + MARGIN + width / 2,
                        y + MARGIN + height / 2 + 6,
                        escape(label)
                    );
                }
                Mark::Cut { y } => {
                    let y = y + MARGIN;
                    let _ = writeln!(
                        out,
                        r##"<line x1="{left}" y1="{y}" x2="{right}" y2="{y}" stroke="#9e9e9e" stroke-width="1.5" stroke-dasharray="8 6"/>"##
                    );
                    let _ = writeln!(
                        out,
                        r##"<text x="{}" y="{}" font-size="14" text-anchor="end" fill="#9e9e9e">cut</text>"##,
                        right - 4,
                        y - 4
                    );
                }
            }
        }

        for (i, note) in self.notes.iter().enumerate() {
            let _ = writeln!(
                out,
                r##"<text x="{left}" y="{}" font-size="16" fill="#757575">• {}</text>"##,
                bottom + MARGIN + 18 + 22 * i as u32,
                escape(note)
            );
        }
        out.push_str("</svg>\n");
        out
    }
}

/// The bars of a 1D barcode as 1 (black) and 0 (white) modules, or the name of the
/// symbology when the preview cannot draw it.
fn barcode_modules(kind: u8, data: &str) -> Result<Vec<u8>, String> {
    use barcoders::sym::{codabar::Codabar, code128::Code128, code39::Code39, code93::Code93};
    use barcoders::sym::{ean13::EAN13, ean8::EAN8, tf::TF};

    let name = match kind {
        65 | 0 => "UPC-A",
        66 | 1 => "UPC-E",
        67 | 2 => "EAN13",
        68 | 3 => "EAN8",
        69 | 4 => "CODE39",
        70 | 5 => "ITF",
        71 | 6 => "CODABAR",
        72 => "CODE93",
        73 => "CODE128",
        74 => "GS1-128",
        _ => "GS1 DataBar",
    };
    let modules = match kind {
        65 | 0 => EAN13::new(format!("0{data}")).map(|c| c.encode()),
        67 | 2 => EAN13::new(data).map(|c| c.encode()),
        68 | 3 => EAN8::new(data).map(|c| c.encode()),
        69 | 4 => Code39::new(data).map(|c| c.encode()),
        70 | 5 => TF::interleaved(data).map(|c| c.encode()),
        71 | 6 => Codabar::new(data).map(|c| c.encode()),
        72 => Code93::new(data).map(|c| c.encode()),
        // Printers read CODE128 data without a code set as set B.
        73 => Code128::new(format!("\u{0181}{data}")).map(|c| c.encode()),
        _ => return Err(name.to_string()),
    };
    modules.map_err(|_| format!("{name} (invalid data)"))
}

fn beeps(times: u8) -> String {
    match times {
        1 => "Beeps once".to_string(),
        2 => "Beeps twice".to_string(),
        n => format!("Beeps {n} times"),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
