use chess::{Board, BoardStatus, ChessMove, Color, File, MoveGen, Piece, Rank, Square};
use eframe::egui;
use egui::{Color32, FontId, Pos2, Rect, Sense, Vec2};
use std::path::{Path, PathBuf};

// ─── Monokai palette ─────────────────────────────────────────────────────────
const MONOKAI_BG:     Color32 = Color32::from_rgb(0x27, 0x28, 0x22);
const MONOKAI_FG:     Color32 = Color32::from_rgb(0xf8, 0xf8, 0xf2);
const MONOKAI_PINK:   Color32 = Color32::from_rgb(0xf9, 0x26, 0x72);
const MONOKAI_GREEN:  Color32 = Color32::from_rgb(0xa6, 0xe2, 0x2e);
const MONOKAI_PURPLE: Color32 = Color32::from_rgb(0xae, 0x81, 0xff);

const LIGHT_SQUARE: Color32 = Color32::from_rgb(0x49, 0x48, 0x3e);
const DARK_SQUARE:  Color32 = Color32::from_rgb(0x1e, 0x1f, 0x1c);

// ─── Приложение ──────────────────────────────────────────────────────────────
struct ChessApp {
    board: Board,
    selected: Option<Square>,
    legal_moves: Vec<ChessMove>,
    flipped: bool,
    font_status: String,
}

impl ChessApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let font_status = setup_fonts(&cc.egui_ctx);
        Self {
            board: Board::default(),
            selected: None,
            legal_moves: Vec::new(),
            flipped: false,
            font_status,
        }
    }

    fn on_square_click(&mut self, sq: Square) {
        if let Some(from) = self.selected {
            if from != sq {
                if let Some(mv) = self.legal_moves.iter().find(|m| m.get_dest() == sq) {
                    self.board = self.board.make_move_new(*mv);
                    self.selected = None;
                    self.legal_moves.clear();
                    return;
                }
            }
        }

        if self.board.piece_on(sq).is_some() {
            let side = self.board.side_to_move();
            if self.board.color_on(sq) == Some(side) {
                if self.selected == Some(sq) {
                    self.selected = None;
                    self.legal_moves.clear();
                } else {
                    self.selected = Some(sq);
                    self.legal_moves = MoveGen::new_legal(&self.board)
                        .filter(|m| m.get_source() == sq)
                        .collect();
                }
                return;
            }
        }

        self.selected = None;
        self.legal_moves.clear();
    }

    fn sq_to_xy(&self, sq: Square, board_size: f32) -> (f32, f32) {
        let s = board_size / 8.0;
        let f = sq.get_file().to_index() as i32;
        let r = sq.get_rank().to_index() as i32;
        if self.flipped {
            ((7 - f) as f32 * s, r as f32 * s)
        } else {
            (f as f32 * s, (7 - r) as f32 * s)
        }
    }

    fn xy_to_sq(&self, x: f32, y: f32, board_size: f32) -> Option<Square> {
        let s = board_size / 8.0;
        let mut file = (x / s).floor() as i32;
        let rank_top = (y / s).floor() as i32;
        if !(0..8).contains(&file) || !(0..8).contains(&rank_top) {
            return None;
        }
        let rank = if self.flipped {
            file = 7 - file;
            rank_top
        } else {
            7 - rank_top
        };
        Some(Square::make_square(
            Rank::from_index(rank as usize),
            File::from_index(file as usize),
        ))
    }
}

// ─── Утилиты ─────────────────────────────────────────────────────────────────
fn piece_to_char(p: Piece) -> char {
    match p {
        Piece::King   => '♚',
        Piece::Queen  => '♛',
        Piece::Rook   => '♜',
        Piece::Bishop => '♝',
        Piece::Knight => '♞',
        Piece::Pawn   => '♟',
    }
}

fn status_text(board: &Board) -> &'static str {
    match board.status() {
        BoardStatus::Ongoing => match board.side_to_move() {
            Color::White => "Ход белых",
            Color::Black => "Ход чёрных",
        },
        BoardStatus::Stalemate => "Пат — ничья",
        BoardStatus::Checkmate => match board.side_to_move() {
            Color::White => "Мат! Победа чёрных",
            Color::Black => "Мат! Победа белых",
        },
    }
}

// ─── Проверка валидности TTF/OTF ─────────────────────────────────────────────
fn is_valid_font_bytes(data: &[u8]) -> bool {
    data.len() >= 12
        && (data.starts_with(&[0x00, 0x01, 0x00, 0x00])
            || data.starts_with(b"OTTO")
            || data.starts_with(b"true")
            || data.starts_with(b"ttcf"))
}

fn describe_invalid(data: &[u8]) -> String {
    let preview_len = data.len().min(60);
    let preview: String = String::from_utf8_lossy(&data[..preview_len])
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    format!("размер {} байт, начало: {:?}", data.len(), preview.trim())
}

// ─── Поиск шрифтов ───────────────────────────────────────────────────────────
fn search_dirs() -> Vec<(PathBuf, usize)> {
    let mut dirs: Vec<(PathBuf, usize)> = Vec::new();
    let mut push = |p: PathBuf, depth: usize| {
        if !dirs.iter().any(|(d, _)| d == &p) {
            dirs.push((p, depth));
        }
    };

    if let Ok(cwd) = std::env::current_dir() {
        push(cwd, 3);
    }
    if let Some(manifest) = option_env!("CARGO_MANIFEST_DIR") {
        push(PathBuf::from(manifest), 3);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            push(parent.to_path_buf(), 1);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        push(PathBuf::from(&home).join(".fonts"), 2);
        push(PathBuf::from(&home).join(".local/share/fonts"), 2);
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        push(PathBuf::from(&local).join("Microsoft/Windows/Fonts"), 1);
    }
    push(PathBuf::from("C:/Windows/Fonts"), 1);
    push(PathBuf::from("/usr/share/fonts"), 3);
    push(PathBuf::from("/Library/Fonts"), 2);
    push(PathBuf::from("/System/Library/Fonts"), 2);

    dirs
}

fn collect_victor_candidates(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return,
    };
    let mut subdirs = Vec::new();
    let mut locals: Vec<(u8, PathBuf)> = Vec::new();

    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if path.is_dir() {
            if matches!(
                name.as_str(),
                "target" | ".git" | "node_modules" | "deps" | "incremental" | ".fingerprint"
            ) {
                continue;
            }
            subdirs.push(path);
            continue;
        }
        let is_font = name.ends_with(".ttf") || name.ends_with(".otf");
        let norm = name.replace([' ', '_'], "-");
        let is_victor = norm.starts_with("victormono") || norm.starts_with("victor-mono");
        if is_font && is_victor {
            let priority = if norm.contains("regular") { 0 } else { 1 };
            locals.push((priority, path));
        }
    }

    locals.sort_by_key(|(p, _)| *p);
    for (_, p) in locals {
        out.push(p);
    }
    for d in subdirs {
        collect_victor_candidates(&d, depth - 1, out);
    }
}

fn find_cyrillic_mono_font() -> Option<PathBuf> {
    let candidates: &[&str] = &[
        // Windows
        "C:/Windows/Fonts/consola.ttf",
        "C:/Windows/Fonts/CascadiaMono.ttf",
        "C:/Windows/Fonts/lucon.ttf",
        // Linux
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
        "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
        // macOS
        "/System/Library/Fonts/Menlo.ttc",
        "/System/Library/Fonts/SFNSMono.ttf",
    ];
    candidates
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
}

fn find_chess_symbol_font() -> Option<PathBuf> {
    let candidates: &[&str] = &[
        "C:/Windows/Fonts/seguisym.ttf",
        "C:/Windows/Fonts/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSerif.ttf",
        "/System/Library/Fonts/Apple Symbols.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/Library/Fonts/Arial Unicode.ttf",
    ];
    candidates
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
}

fn insert_font_at(
    fonts: &mut egui::FontDefinitions,
    name: &str,
    data: Vec<u8>,
    priority_from_start: usize,
) {
    fonts
        .font_data
        .insert(name.to_owned(), egui::FontData::from_owned(data).into());
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let list = fonts.families.entry(fam).or_default();
        let idx = priority_from_start.min(list.len());
        list.insert(idx, name.to_owned());
    }
}

fn setup_fonts(ctx: &egui::Context) -> String {
    let mut fonts = egui::FontDefinitions::default();
    let mut status: String;

    // --- 1. Ищем Victor Mono среди всех кандидатов, проверяя валидность ---
    let mut candidates = Vec::new();
    for (dir, depth) in search_dirs() {
        collect_victor_candidates(&dir, depth, &mut candidates);
    }

    let mut victor_loaded = false;
    let mut first_invalid: Option<(PathBuf, String)> = None;

    for path in &candidates {
        match std::fs::read(path) {
            Ok(data) => {
                if is_valid_font_bytes(&data) {
                    insert_font_at(&mut fonts, "victor_mono", data, 0);
                    victor_loaded = true;
                    status = format!("Victor Mono: {}", path.display());
                    break;
                } else {
                    let info = describe_invalid(&data);
                    if first_invalid.is_none() {
                        first_invalid = Some((path.clone(), info));
                    }
                }
            }
            Err(e) => {
                if first_invalid.is_none() {
                    first_invalid = Some((path.clone(), format!("ошибка чтения: {e}")));
                }
            }
        }
    }

    if !victor_loaded {
        status = match first_invalid {
            Some((path, info)) => format!(
                "Victor Mono НЕВАЛИДЕН: {} ({}) — скачай настоящий TTF (не LFS-указатель/WOFF)",
                path.display(),
                info
            ),
            None => "Victor Mono НЕ найден — положи VictorMono-Regular.ttf рядом с Cargo.toml или .exe".to_owned(),
        };
    }

    // --- 2. Кириллический моноширинный фолбэк (если в Victor Mono нет кириллицы) ---
    let mut cyr_idx = if victor_loaded { 1 } else { 0 };
    if let Some(path) = find_cyrillic_mono_font() {
        if let Ok(data) = std::fs::read(&path) {
            if is_valid_font_bytes(&data) {
                insert_font_at(&mut fonts, "cyrillic_mono", data, cyr_idx);
                cyr_idx += 1;
                if !victor_loaded {
                    // если Victor Mono не загружен, хотя бы покажем, что используем фолбэк
                    status.push_str(&format!(
                        " | фолбэк: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ));
                }
            }
        }
    }

    // --- 3. Шрифт с шахматными символами ♚♛♜♝♞♟ ---
    if let Some(path) = find_chess_symbol_font() {
        if let Ok(data) = std::fs::read(&path) {
            if is_valid_font_bytes(&data) {
                insert_font_at(&mut fonts, "chess_symbols", data, cyr_idx);
                status.push_str(&format!(
                    " | фигуры: {}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
        }
    }

    println!("[fonts] {status}");
    ctx.set_fonts(fonts);
    status
}

// ─── UI ──────────────────────────────────────────────────────────────────────
impl eframe::App for ChessApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = MONOKAI_BG;
        visuals.window_fill = MONOKAI_BG;
        visuals.override_text_color = Some(MONOKAI_FG);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x3a, 0x3b, 0x33);
        visuals.widgets.hovered.bg_fill  = MONOKAI_PURPLE;
        visuals.widgets.active.bg_fill   = MONOKAI_PINK;
        ctx.set_visuals(visuals);

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(MONOKAI_BG))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        if ui.button("🔄 Новая партия").clicked() {
                            self.board = Board::default();
                            self.selected = None;
                            self.legal_moves.clear();
                        }
                        if ui.button("⇅ Перевернуть").clicked() {
                            self.flipped = !self.flipped;
                        }
                        ui.separator();
                        ui.colored_label(MONOKAI_GREEN, status_text(&self.board));
                    });

                    ui.add_space(10.0);

                    let board_size = 640.0_f32
                        .min(ui.available_width() - 24.0)
                        .max(200.0);
                    let (response, painter) =
                        ui.allocate_painter(Vec2::splat(board_size), Sense::click());
                    let rect = response.rect;
                    let sq_size = board_size / 8.0;

                    for f in 0..8 {
                        for r in 0..8 {
                            let sq = Square::make_square(
                                Rank::from_index(r),
                                File::from_index(f),
                            );
                            let (x, y) = self.sq_to_xy(sq, board_size);
                            let sq_rect = Rect::from_min_size(
                                Pos2::new(rect.min.x + x, rect.min.y + y),
                                Vec2::splat(sq_size),
                            );

                            let is_light = (f + r) % 2 == 1;
                            painter.rect_filled(
                                sq_rect,
                                0.0,
                                if is_light { LIGHT_SQUARE } else { DARK_SQUARE },
                            );

                            if self.selected == Some(sq) {
                                painter.rect_filled(
                                    sq_rect,
                                    0.0,
                                    Color32::from_rgba_unmultiplied(249, 38, 114, 90),
                                );
                            }

                            if self.legal_moves.iter().any(|m| m.get_dest() == sq) {
                                if self.board.piece_on(sq).is_some() {
                                    painter.circle_stroke(
                                        sq_rect.center(),
                                        sq_size * 0.42,
                                        egui::Stroke::new(
                                            4.0_f32,
                                            Color32::from_rgba_unmultiplied(166, 226, 46, 200),
                                        ),
                                    );
                                } else {
                                    painter.circle_filled(
                                        sq_rect.center(),
                                        sq_size * 0.14,
                                        Color32::from_rgba_unmultiplied(166, 226, 46, 200),
                                    );
                                }
                            }
                        }
                    }

                    for f in 0..8 {
                        for r in 0..8 {
                            let sq = Square::make_square(
                                Rank::from_index(r),
                                File::from_index(f),
                            );
                            if let Some(piece) = self.board.piece_on(sq) {
                                let (x, y) = self.sq_to_xy(sq, board_size);
                                let center = Pos2::new(
                                    rect.min.x + x + sq_size / 2.0,
                                    rect.min.y + y + sq_size / 2.0,
                                );
                                let side = self.board.color_on(sq).unwrap();
                                let ch = piece_to_char(piece);
                                let font = FontId::new(
                                    sq_size * 0.74,
                                    egui::FontFamily::Proportional,
                                );

                                let (fill, outline) = match side {
                                    Color::White => (
                                        MONOKAI_FG,
                                        Color32::from_rgb(0x10, 0x10, 0x10),
                                    ),
                                    Color::Black => (
                                        Color32::from_rgb(0x10, 0x10, 0x10),
                                        MONOKAI_FG,
                                    ),
                                };

                                for (dx, dy) in [
                                    (-1.5_f32, 0.0_f32),
                                    (1.5, 0.0),
                                    (0.0, -1.5),
                                    (0.0, 1.5),
                                ] {
                                    painter.text(
                                        center + Vec2::new(dx, dy),
                                        egui::Align2::CENTER_CENTER,
                                        ch.to_string(),
                                        font.clone(),
                                        outline,
                                    );
                                }
                                painter.text(
                                    center,
                                    egui::Align2::CENTER_CENTER,
                                    ch.to_string(),
                                    font,
                                    fill,
                                );
                            }
                        }
                    }

                    if response.clicked() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let rel = pos - rect.min;
                            if let Some(sq) = self.xy_to_sq(rel.x, rel.y, board_size) {
                                self.on_square_click(sq);
                            }
                        }
                    }

                    ui.add_space(10.0);
                    ui.colored_label(
                        Color32::from_rgb(0x75, 0x71, 0x5e),
                        "Кликните фигуру, затем подсвеченную клетку для хода.",
                    );
                    ui.add_space(4.0);
                    ui.colored_label(
                        Color32::from_rgb(0x75, 0x71, 0x5e),
                        egui::RichText::new(self.font_status.as_str()).size(11.0),
                    );
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([720.0, 780.0]),
        ..Default::default()
    };
    eframe::run_native(
        "chess-monokai",
        options,
        Box::new(|cc| Box::new(ChessApp::new(cc))),
    )
}