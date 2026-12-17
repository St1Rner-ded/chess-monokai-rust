// === [BLOCK: 1_IMPORTS_AND_STATE] ===
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chess::{Board, BoardStatus, ChessMove, Color, File, MoveGen, Piece, Rank, Square};
use eframe::egui;
use egui::{Color32, FontId, Pos2, Rect, Sense, Vec2};
use std::path::PathBuf;

// ─── Monokai palette ─────────────────────────────────────────────────────────
const MONOKAI_BG: Color32 = Color32::from_rgb(0x27, 0x28, 0x22);
const MONOKAI_PANEL: Color32 = Color32::from_rgb(0x1e, 0x1f, 0x1c);
const MONOKAI_FG: Color32 = Color32::from_rgb(0xf8, 0xf8, 0xf2);
const MONOKAI_COMMENT: Color32 = Color32::from_rgb(0x75, 0x71, 0x5e);
const MONOKAI_PINK: Color32 = Color32::from_rgb(0xf9, 0x26, 0x72);
const MONOKAI_GREEN: Color32 = Color32::from_rgb(0xa6, 0xe2, 0x2e);
const MONOKAI_PURPLE: Color32 = Color32::from_rgb(0xae, 0x81, 0xff);
const MONOKAI_YELLOW: Color32 = Color32::from_rgb(0xe6, 0xdb, 0x74);
const MONOKAI_ORANGE: Color32 = Color32::from_rgb(0xfd, 0x97, 0x1f);

const LIGHT_SQUARE: Color32 = Color32::from_rgb(0x49, 0x48, 0x3e);
const DARK_SQUARE: Color32 = Color32::from_rgb(0x1e, 0x1f, 0x1c);

// ─── Приложение ──────────────────────────────────────────────────────────────
struct ChessApp {
    boards: Vec<Board>,
    moves: Vec<ChessMove>,
    move_history: Vec<String>,
    view_index: usize,
    selected: Option<Square>,
    legal_moves: Vec<ChessMove>,
    flipped: bool,
    pending_promotion: Option<(Square, Square)>,
    marked_squares: Vec<Square>,
    arrows: Vec<(Square, Square)>,
    right_drag_start: Option<Square>,
    show_import: bool,
    import_text: String,
    import_error: Option<String>,
    sound: SoundEngine,
}
// === [BLOCK: 2_HISTORY_AND_PGN_IMPORT] ===
impl ChessApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_visuals(&cc.egui_ctx);

        Self {
            boards: vec![Board::default()],
            moves: Vec::new(),
            move_history: Vec::new(),
            view_index: 0,
            selected: None,
            legal_moves: Vec::new(),
            flipped: false,
            pending_promotion: None,
            marked_squares: Vec::new(),
            arrows: Vec::new(),
            right_drag_start: None,
            show_import: false,
            import_text: String::new(),
            import_error: None,
            sound: SoundEngine::new(),
        }
    }

    fn current_board(&self) -> &Board {
        &self.boards[self.view_index]
    }

    fn last_move(&self) -> Option<(Square, Square)> {
        if self.view_index == 0 {
            None
        } else {
            let mv = self.moves[self.view_index - 1];
            Some((mv.get_source(), mv.get_dest()))
        }
    }

    fn clear_annotations(&mut self) {
        self.marked_squares.clear();
        self.arrows.clear();
        self.right_drag_start = None;
    }

    fn reset_game(&mut self) {
        self.boards = vec![Board::default()];
        self.moves.clear();
        self.move_history.clear();
        self.view_index = 0;
        self.selected = None;
        self.legal_moves.clear();
        self.pending_promotion = None;
        self.clear_annotations();
    }

    fn go_to_move(&mut self, index: usize) {
        let max_idx = self.boards.len().saturating_sub(1);
        let new_idx = index.min(max_idx);
        if new_idx != self.view_index {
            self.sound.play(SoundKind::Move);
        }
        self.view_index = new_idx;
        self.selected = None;
        self.legal_moves.clear();
        self.pending_promotion = None;
        self.clear_annotations();
    }

    fn load_pgn_text(&mut self, text: &str) -> Result<(), String> {
        let mut board = Board::default();
        let mut boards = vec![board];
        let mut moves = Vec::new();
        let mut history = Vec::new();

        for token in tokenize_pgn(text) {
            if matches!(token.as_str(), "1-0" | "0-1" | "1/2-1/2" | "*") {
                break;
            }
            let mv = parse_san_move(&board, &token)
                .ok_or_else(|| format!("Не удалось разобрать ход: «{token}»"))?;
            let san = move_to_san(&board, mv);
            board = board.make_move_new(mv);
            boards.push(board);
            moves.push(mv);
            history.push(san);
        }

        if moves.is_empty() {
            return Err("В тексте не найдено ни одного хода".to_owned());
        }

        self.boards = boards;
        self.moves = moves;
        self.move_history = history;
        self.view_index = self.boards.len() - 1;
        self.selected = None;
        self.legal_moves.clear();
        self.pending_promotion = None;
        self.clear_annotations();
        Ok(())
    }
}
// === [BLOCK: 3_GAME_LOGIC_AND_INPUT] ===
impl ChessApp {
    fn execute_move(&mut self, mv: ChessMove) {
        if self.view_index < self.moves.len() {
            self.boards.truncate(self.view_index + 1);
            self.moves.truncate(self.view_index);
            self.move_history.truncate(self.view_index);
        }

        let prev_board = *self.current_board();
        let san = move_to_san(&prev_board, mv);
        let next_board = prev_board.make_move_new(mv);

        // Определяем тип звука по характеру хода
        let is_capture = prev_board.piece_on(mv.get_dest()).is_some()
            || (prev_board.piece_on(mv.get_source()) == Some(Piece::Pawn)
                && mv.get_source().get_file() != mv.get_dest().get_file());
        let is_castle = prev_board.piece_on(mv.get_source()) == Some(Piece::King)
            && (mv.get_dest().get_file().to_index() as i32
                - mv.get_source().get_file().to_index() as i32)
                .abs()
                == 2;

        let kind = match next_board.status() {
            BoardStatus::Checkmate | BoardStatus::Stalemate => SoundKind::GameEnd,
            _ if next_board.checkers().popcnt() > 0 => SoundKind::Check,
            _ if is_capture => SoundKind::Capture,
            _ if is_castle => SoundKind::Castle,
            _ => SoundKind::Move,
        };
        self.sound.play(kind);

        self.boards.push(next_board);
        self.moves.push(mv);
        self.move_history.push(san);
        self.view_index = self.boards.len() - 1;

        self.selected = None;
        self.legal_moves.clear();
        self.pending_promotion = None;
        self.clear_annotations();
    }


    fn on_square_click(&mut self, sq: Square) {
        self.clear_annotations();

        if self.pending_promotion.is_some() {
            return;
        }

        if let Some(from) = self.selected {
            if from != sq {
                let matching_moves: Vec<ChessMove> = self
                    .legal_moves
                    .iter()
                    .copied()
                    .filter(|m| m.get_dest() == sq)
                    .collect();

                if !matching_moves.is_empty() {
                    if matching_moves[0].get_promotion().is_some() {
                        self.pending_promotion = Some((from, sq));
                        return;
                    }
                    self.execute_move(matching_moves[0]);
                    return;
                }
            }
        }

        let board = *self.current_board();
        if board.piece_on(sq).is_some() {
            let side = board.side_to_move();
            if board.color_on(sq) == Some(side) {
                if self.selected == Some(sq) {
                    self.selected = None;
                    self.legal_moves.clear();
                } else {
                    self.selected = Some(sq);
                    self.legal_moves = MoveGen::new_legal(&board)
                        .filter(|m| m.get_source() == sq)
                        .collect();
                }
                return;
            }
        }

        self.selected = None;
        self.legal_moves.clear();
    }

    fn on_right_release(&mut self, end_sq: Square) {
        if let Some(start_sq) = self.right_drag_start.take() {
            if start_sq == end_sq {
                if let Some(pos) = self.marked_squares.iter().position(|&s| s == end_sq) {
                    self.marked_squares.remove(pos);
                } else {
                    self.marked_squares.push(end_sq);
                }
            } else {
                let arrow = (start_sq, end_sq);
                if let Some(pos) = self.arrows.iter().position(|&a| a == arrow) {
                    self.arrows.remove(pos);
                } else {
                    self.arrows.push(arrow);
                }
            }
        }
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
// === [BLOCK: 4_PGN_AND_SAN_PARSER] ===
fn tokenize_pgn(text: &str) -> Vec<String> {
    let mut cleaned = String::new();
    let mut in_tag = false;
    let mut in_comment = false;

    for ch in text.chars() {
        match ch {
            '[' if !in_comment => in_tag = true,
            ']' if in_tag => in_tag = false,
            '{' if !in_tag => in_comment = true,
            '}' if in_comment => in_comment = false,
            _ if !in_tag && !in_comment => cleaned.push(ch),
            _ => {}
        }
    }

    let mut tokens = Vec::new();
    for raw in cleaned.split_whitespace() {
        let mut s = raw.trim();
        if let Some(dot_idx) = s.rfind('.') {
            s = &s[dot_idx + 1..];
        }
        let s = s.trim_matches(|c| matches!(c, '(' | ')' | '!' | '?' | ','));
        if !s.is_empty() {
            tokens.push(s.to_owned());
        }
    }
    tokens
}

fn parse_san_move(board: &Board, token: &str) -> Option<ChessMove> {
    let clean = token
        .trim_end_matches(['+', '#', '!', '?'])
        .replace('0', "O");

    for mv in MoveGen::new_legal(board) {
        let candidate = move_to_san(board, mv)
            .trim_end_matches(['+', '#'])
            .to_owned();
        if candidate == clean {
            return Some(mv);
        }
    }
    None
}

fn move_to_san(board: &Board, mv: ChessMove) -> String {
    let src = mv.get_source();
    let dst = mv.get_dest();
    let piece = board.piece_on(src).unwrap_or(Piece::Pawn);
    let next_board = board.make_move_new(mv);

    let suffix = match next_board.status() {
        BoardStatus::Checkmate => "#",
        _ if next_board.checkers().popcnt() > 0 => "+",
        _ => "",
    };

    if piece == Piece::King {
        let diff = dst.get_file().to_index() as i32 - src.get_file().to_index() as i32;
        if diff == 2 {
            return format!("O-O{suffix}");
        } else if diff == -2 {
            return format!("O-O-O{suffix}");
        }
    }

    let is_capture = board.piece_on(dst).is_some()
        || (piece == Piece::Pawn && src.get_file() != dst.get_file());

    let mut san = String::new();

    if piece == Piece::Pawn {
        if is_capture {
            san.push((b'a' + src.get_file().to_index() as u8) as char);
        }
    } else {
        let letter = match piece {
            Piece::King => 'K',
            Piece::Queen => 'Q',
            Piece::Rook => 'R',
            Piece::Bishop => 'B',
            Piece::Knight => 'N',
            Piece::Pawn => unreachable!(),
        };
        san.push(letter);

        let others: Vec<Square> = MoveGen::new_legal(board)
            .filter(|m| {
                m.get_dest() == dst
                    && m.get_source() != src
                    && board.piece_on(m.get_source()) == Some(piece)
            })
            .map(|m| m.get_source())
            .collect();

        if !others.is_empty() {
            let same_file = others.iter().any(|s| s.get_file() == src.get_file());
            let same_rank = others.iter().any(|s| s.get_rank() == src.get_rank());
            if !same_file {
                san.push((b'a' + src.get_file().to_index() as u8) as char);
            } else if !same_rank {
                san.push((b'1' + src.get_rank().to_index() as u8) as char);
            } else {
                san.push((b'a' + src.get_file().to_index() as u8) as char);
                san.push((b'1' + src.get_rank().to_index() as u8) as char);
            }
        }
    }

    if is_capture {
        san.push('x');
    }

    san.push_str(&format!("{dst}"));

    if let Some(promo) = mv.get_promotion() {
        let p_char = match promo {
            Piece::Queen => 'Q',
            Piece::Rook => 'R',
            Piece::Bishop => 'B',
            Piece::Knight => 'N',
            _ => 'Q',
        };
        san.push('=');
        san.push(p_char);
    }

    san.push_str(suffix);
    san
}
// === [BLOCK: 5_FONTS_AND_HELPERS] ===
fn piece_to_char(p: Piece) -> char {
    match p {
        Piece::King => '♚',
        Piece::Queen => '♛',
        Piece::Rook => '♜',
        Piece::Bishop => '♝',
        Piece::Knight => '♞',
        Piece::Pawn => '♟',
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

fn find_chess_symbol_font() -> Option<PathBuf> {
    let candidates = [
        "C:/Windows/Fonts/seguisym.ttf",
        "C:/Windows/Fonts/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
        "/System/Library/Fonts/Apple Symbols.ttf",
    ];
    candidates.iter().map(PathBuf::from).find(|p| p.exists())
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "victor_mono".to_owned(),
        egui::FontData::from_static(include_bytes!("../VictorMono-Italic.ttf")).into(),
    );

    let mut family_order = vec!["victor_mono".to_owned()];

    if let Some(path) = find_chess_symbol_font() {
        if let Ok(data) = std::fs::read(path) {
            fonts.font_data.insert(
                "chess_symbols".to_owned(),
                egui::FontData::from_owned(data).into(),
            );
            family_order.push("chess_symbols".to_owned());
        }
    }

    family_order.extend([
        "Ubuntu-Light".to_owned(),
        "NotoEmoji-Regular".to_owned(),
        "emoji-icon-font".to_owned(),
    ]);

    fonts
        .families
        .insert(egui::FontFamily::Proportional, family_order.clone());
    fonts
        .families
        .insert(egui::FontFamily::Monospace, family_order);

    ctx.set_fonts(fonts);
}

fn setup_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = MONOKAI_BG;
    visuals.window_fill = MONOKAI_BG;
    visuals.override_text_color = Some(MONOKAI_FG);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x3a, 0x3b, 0x33);
    visuals.widgets.hovered.bg_fill = MONOKAI_PURPLE;
    visuals.widgets.active.bg_fill = MONOKAI_PINK;
    ctx.set_visuals(visuals);
}

fn draw_arrow(painter: &egui::Painter, from: Pos2, to: Pos2, sq_size: f32, color: Color32) {
    let dir = to - from;
    let len = dir.length();
    if len < 1.0 {
        return;
    }

    let stroke_w = sq_size * 0.15;
    let head_len = sq_size * 0.36;
    let head_half_w = sq_size * 0.24;

    // Проверяем, является ли вектор ходом коня (2 клетки по одной оси и 1 по другой)
    let dx_cells = (dir.x / sq_size).abs().round() as i32;
    let dy_cells = (dir.y / sq_size).abs().round() as i32;
    let is_knight = (dx_cells == 2 && dy_cells == 1) || (dx_cells == 1 && dy_cells == 2);

    if is_knight {
        // Точка изгиба: сначала идём на 2 клетки по длинной оси
        let elbow = if dx_cells == 2 {
            Pos2::new(to.x, from.y)
        } else {
            Pos2::new(from.x, to.y)
        };

        let unit1 = (elbow - from).normalized();
        let unit2 = (to - elbow).normalized();
        let perp2 = Vec2::new(-unit2.y, unit2.x);

        let start = from + unit1 * (sq_size * 0.22);
        let tip = to - unit2 * (sq_size * 0.12);
        let shaft_end = tip - unit2 * (head_len * 0.75);

        // Первое колено (с небольшим нахлёстом на угол, чтобы не было разрыва)
        painter.line_segment(
            [start, elbow + unit1 * (stroke_w * 0.45)],
            egui::Stroke::new(stroke_w, color),
        );
        // Второе колено от угла до наконечника
        painter.line_segment(
            [elbow - unit2 * (stroke_w * 0.45), shaft_end],
            egui::Stroke::new(stroke_w, color),
        );

        let head = vec![
            tip,
            tip - unit2 * head_len + perp2 * head_half_w,
            tip - unit2 * head_len - perp2 * head_half_w,
        ];
        painter.add(egui::Shape::convex_polygon(
            head,
            color,
            egui::Stroke::NONE,
        ));
        return;
    }

    // Обычная прямая стрелка для остальных фигур
    let unit = dir / len;
    let perp = Vec2::new(-unit.y, unit.x);

    let start = from + unit * (sq_size * 0.22);
    let tip = to - unit * (sq_size * 0.12);
    let shaft_end = tip - unit * (head_len * 0.75);

    painter.line_segment([start, shaft_end], egui::Stroke::new(stroke_w, color));

    let head = vec![
        tip,
        tip - unit * head_len + perp * head_half_w,
        tip - unit * head_len - perp * head_half_w,
    ];
    painter.add(egui::Shape::convex_polygon(
        head,
        color,
        egui::Stroke::NONE,
    ));
}
fn read_clipboard_text() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Clipboard"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if text.is_empty() { None } else { Some(text) }
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}
fn piece_value(p: Piece) -> i32 {
    match p {
        Piece::Queen => 9,
        Piece::Rook => 5,
        Piece::Bishop | Piece::Knight => 3,
        Piece::Pawn => 1,
        Piece::King => 0,
    }
}

/// Возвращает (фигуры, срубленные `capturer`, его перевес по очкам если > 0)
fn captured_summary(board: &Board, capturer: Color) -> (Vec<Piece>, i32) {
    let victim = !capturer;
    let order = [
        (Piece::Queen, 1_i32),
        (Piece::Rook, 2),
        (Piece::Bishop, 2),
        (Piece::Knight, 2),
        (Piece::Pawn, 8),
    ];

    let mut captured = Vec::new();
    for (piece, start_cnt) in order {
        let on_board = (board.pieces(piece) & board.color_combined(victim)).popcnt() as i32;
        let missing = (start_cnt - on_board).max(0);
        for _ in 0..missing {
            captured.push(piece);
        }
    }

    let mat_score = |color: Color| -> i32 {
        order
            .iter()
            .map(|(p, _)| {
                let cnt = (board.pieces(*p) & board.color_combined(color)).popcnt() as i32;
                cnt * piece_value(*p)
            })
            .sum()
    };

    let diff = mat_score(capturer) - mat_score(victim);
    (captured, diff.max(0))
}

fn draw_captured_bar(ui: &mut egui::Ui, board: &Board, capturer: Color, board_size: f32) {
    let (pieces, advantage) = captured_summary(board, capturer);
    let label = match capturer {
        Color::White => "Белые:",
        Color::Black => "Чёрные:",
    };

    ui.allocate_ui_with_layout(
        Vec2::new(board_size, 22.0),
        egui::Layout::left_to_right(egui::Align::Center),

        |ui| {
            ui.colored_label(MONOKAI_COMMENT, egui::RichText::new(label).size(13.0));
            ui.add_space(4.0);

            if pieces.is_empty() && advantage == 0 {
                ui.colored_label(MONOKAI_COMMENT, egui::RichText::new("—").size(13.0));
                return;
            }

            let icon_color = match capturer {
                Color::White => MONOKAI_YELLOW,
                Color::Black => MONOKAI_FG,
            };

            let mut icons = String::new();
            for p in &pieces {
                icons.push(piece_to_char(*p));
            }
            if !icons.is_empty() {
                ui.colored_label(icon_color, egui::RichText::new(icons).size(17.0));
            }

            if advantage > 0 {
                ui.add_space(6.0);
                ui.colored_label(
                    MONOKAI_GREEN,
                    egui::RichText::new(format!("+{advantage}"))
                        .monospace()
                        .strong()
                        .size(14.0),
                );
            }
        },
    );
}
fn build_monokai_knight_icon() -> egui::IconData {
    let size = 64_usize;
    let mut rgba = vec![0_u8; size * size * 4];

    let sprite: [&str; 32] = [
        "................................",
        "................................",
        "...........###..................",
        "..........#####.................",
        ".........########...............",
        "........###########.............",
        ".......#############............",
        "......###############...........",
        ".....#################..........",
        "....######.############.........",
        "...####################.........",
        "..######################........",
        "..######################........",
        ".########################.......",
        ".########################.......",
        ".##########..############.......",
        "..########....###########.......",
        "...######.....###########.......",
        "..............###########.......",
        ".............############.......",
        "............#############.......",
        "...........##############.......",
        "..........###############.......",
        ".........################.......",
        "........##################......",
        ".......####################.....",
        "......######################....",
        ".....########################...",
        "....##########################..",
        "....##########################..",
        "................................",
        "................................",
    ];

    let is_knight = |x: f32, y: f32| -> bool {
        let sx = (x * 0.5).floor() as i32;
        let sy = (y * 0.5).floor() as i32;
        if !(0..32).contains(&sx) || !(0..32).contains(&sy) {
            return false;
        }
        sprite[sy as usize].as_bytes()[sx as usize] == b'#'
    };

    for y in 0..size {
        for x in 0..size {
            let mut bg_hits = 0.0_f32;
            let mut knight_hits = 0.0_f32;
            let mut border_hits = 0.0_f32;

            for sub_y in [0.25_f32, 0.75] {
                for sub_x in [0.25_f32, 0.75] {
                    let fx = x as f32 + sub_x;
                    let fy = y as f32 + sub_y;

                    let cx = (fx - 32.0).abs() - 20.0;
                    let cy = (fy - 32.0).abs() - 20.0;
                    let outside =
                        Vec2::new(cx.max(0.0), cy.max(0.0)).length() + cx.min(0.0).max(cy.min(0.0));
                    let dist = outside - 10.0;

                    if dist <= 0.0 {
                        bg_hits += 0.25;
                        if dist >= -2.4 {
                            border_hits += 0.25;
                        }
                        if is_knight(fx, fy) {
                            knight_hits += 0.25;
                        }
                    }
                }
            }

            let idx = (y * size + x) * 4;
            if bg_hits == 0.0 {
                rgba[idx + 3] = 0;
                continue;
            }

            // Базовый фон Monokai (#272822 -> 39, 40, 34)
            let mut r = 39.0_f32;
            let mut g = 40.0_f32;
            let mut b = 34.0_f32;

            // Неоновая рамка: Monokai Purple (174, 129, 255) -> Monokai Green (166, 226, 46)
            if border_hits > 0.0 {
                let t = (x + y) as f32 / (2.0 * size as f32);
                let br = 174.0 * (1.0 - t) + 166.0 * t;
                let bg_c = 129.0 * (1.0 - t) + 226.0 * t;
                let bb = 255.0 * (1.0 - t) + 46.0 * t;
                r = r * (1.0 - border_hits) + br * border_hits;
                g = g * (1.0 - border_hits) + bg_c * border_hits;
                b = b * (1.0 - border_hits) + bb * border_hits;
            }

            // Силуэт коня: Monokai Pink (249, 38, 114) -> Monokai Yellow (230, 219, 116)
            if knight_hits > 0.0 {
                let t = (x as f32 * 0.4 + y as f32 * 0.6) / size as f32;
                let kr = 249.0 * (1.0 - t) + 230.0 * t;
                let kg = 38.0 * (1.0 - t) + 219.0 * t;
                let kb = 114.0 * (1.0 - t) + 116.0 * t;
                r = r * (1.0 - knight_hits) + kr * knight_hits;
                g = g * (1.0 - knight_hits) + kg * knight_hits;
                b = b * (1.0 - knight_hits) + kb * knight_hits;
            }

            rgba[idx] = r.round() as u8;
            rgba[idx + 1] = g.round() as u8;
            rgba[idx + 2] = b.round() as u8;
            rgba[idx + 3] = (bg_hits * 255.0).round() as u8;
        }
    }

    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

// === [BLOCK: 5B_SOUND_ENGINE] ===
#[derive(Clone, Copy)]
enum SoundKind {
    Move,
    Capture,
    Check,
    Castle,
    GameEnd,
}

struct SoundEngine {
    _stream: Option<rodio::OutputStream>,
    handle: Option<rodio::OutputStreamHandle>,
    muted: bool,
}

impl SoundEngine {
    fn new() -> Self {
        match rodio::OutputStream::try_default() {
            Ok((stream, handle)) => Self {
                _stream: Some(stream),
                handle: Some(handle),
                muted: false,
            },
            Err(_) => Self {
                _stream: None,
                handle: None,
                muted: true,
            },
        }
    }

    fn play(&self, kind: SoundKind) {
        if self.muted {
            return;
        }
        let Some(handle) = &self.handle else { return };
        let Ok(sink) = rodio::Sink::try_new(handle) else { return };

        let samples = synth_sound(kind);
        let source = rodio::buffer::SamplesBuffer::new(1, 44_100, samples);
        sink.append(source);
        sink.detach();
    }
}

fn synth_sound(kind: SoundKind) -> Vec<f32> {
    let sr = 44_100.0_f32;
    let tau = std::f32::consts::TAU;

    let add_click = |buf: &mut Vec<f32>, offset_sec: f32, dur_sec: f32, f0: f32, f1: f32, amp: f32| {
        let start = (offset_sec * sr) as usize;
        let len = (dur_sec * sr) as usize;
        if buf.len() < start + len {
            buf.resize(start + len, 0.0);
        }
        let mut phase = 0.0_f32;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let env = (1.0 - t).powf(3.2);
            let freq = f0 + (f1 - f0) * t;
            phase += tau * freq / sr;
            let body = phase.sin() * 0.75 + (phase * 2.3).sin() * 0.25;
            buf[start + i] += body * env * amp;
        }
    };

    let mut buf = Vec::new();
    match kind {
        SoundKind::Move => {
            // Мягкий деревянный стук фигуры о доску
            add_click(&mut buf, 0.0, 0.065, 240.0, 95.0, 0.35);
        }
        SoundKind::Capture => {
            // Более резкий и плотный удар при взятии
            add_click(&mut buf, 0.0, 0.035, 520.0, 140.0, 0.42);
            add_click(&mut buf, 0.015, 0.075, 210.0, 75.0, 0.40);
        }
        SoundKind::Castle => {
            // Двойной стук (король + ладья)
            add_click(&mut buf, 0.0, 0.06, 240.0, 95.0, 0.32);
            add_click(&mut buf, 0.085, 0.065, 270.0, 105.0, 0.32);
        }
        SoundKind::Check => {
            // Звонкий предупреждающий акцент при шахе
            add_click(&mut buf, 0.0, 0.05, 250.0, 100.0, 0.28);
            add_click(&mut buf, 0.02, 0.14, 660.0, 620.0, 0.22);
        }
        SoundKind::GameEnd => {
            // Финальный двутоновый аккорд (мат / пат)
            add_click(&mut buf, 0.0, 0.18, 440.0, 440.0, 0.22);
            add_click(&mut buf, 0.12, 0.28, 554.37, 554.37, 0.24);
        }
    }
    buf
}
// === [BLOCK: 6_SIDE_PANEL_MOVES] ===
impl ChessApp {
    fn draw_moves_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("moves_panel")
            .resizable(true)
            .default_width(245.0)
            .width_range(190.0..=360.0)
            .frame(egui::Frame::default().fill(MONOKAI_PANEL).inner_margin(12.0))
            .show(ctx, |ui| {

                ui.colored_label(MONOKAI_PURPLE, egui::RichText::new("История ходов").strong());
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    if ui
                        .small_button("Copy PGN")
                        .on_hover_text("Скопировать партию в буфер")
                        .clicked()
                    {
                        let mut pgn = String::new();
                        for (i, pair) in self.move_history.chunks(2).enumerate() {
                            pgn.push_str(&format!("{}. {} ", i + 1, pair[0]));
                            if let Some(black) = pair.get(1) {
                                pgn.push_str(&format!("{black} "));
                            }
                        }
                        ctx.copy_text(pgn.trim().to_owned());
                    }

                    if ui
                        .small_button("Paste PGN")
                        .on_hover_text("Загрузить партию из текста")
                        .clicked()
                    {
                        self.show_import = true;
                        self.import_error = None;
                    }
                });

                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    let can_back = self.view_index > 0;
                    let can_fwd = self.view_index + 1 < self.boards.len();

                    if ui.add_enabled(can_back, egui::Button::new("|<")).clicked() {
                        self.go_to_move(0);
                    }
                    if ui.add_enabled(can_back, egui::Button::new("<")).clicked() {
                        self.go_to_move(self.view_index.saturating_sub(1));
                    }
                    if ui.add_enabled(can_fwd, egui::Button::new(">")).clicked() {
                        self.go_to_move(self.view_index + 1);
                    }
                    if ui.add_enabled(can_fwd, egui::Button::new(">|")).clicked() {
                        self.go_to_move(self.boards.len().saturating_sub(1));
                    }
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                let mut jump_to: Option<usize> = None;

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.move_history.is_empty() {
                            ui.colored_label(
                                MONOKAI_COMMENT,
                                egui::RichText::new("Ходов пока нет...").italics(),
                            );
                            return;
                        }

                        egui::Grid::new("moves_grid")
                            .num_columns(3)
                            .spacing([10.0, 4.0])
                            .show(ui, |ui| {
                                for (idx, pair) in self.move_history.chunks(2).enumerate() {
                                    ui.colored_label(
                                        MONOKAI_COMMENT,
                                        egui::RichText::new(format!("{}.", idx + 1)).monospace(),
                                    );

                                    let w_move_idx = idx * 2 + 1;
                                    let w_active = self.view_index == w_move_idx;
                                    let w_text = egui::RichText::new(&pair[0])
                                        .monospace()
                                        .italics()
                                        .color(if w_active { MONOKAI_BG } else { MONOKAI_FG });
                                    if ui.selectable_label(w_active, w_text).clicked() {
                                        jump_to = Some(w_move_idx);
                                    }

                                    if let Some(black_move) = pair.get(1) {
                                        let b_move_idx = idx * 2 + 2;
                                        let b_active = self.view_index == b_move_idx;
                                        let b_text = egui::RichText::new(black_move)
                                            .monospace()
                                            .italics()
                                            .color(if b_active {
                                                MONOKAI_BG
                                            } else {
                                                MONOKAI_YELLOW
                                            });
                                        if ui.selectable_label(b_active, b_text).clicked() {
                                            jump_to = Some(b_move_idx);
                                        }
                                    } else {
                                        ui.label("");
                                    }
                                    ui.end_row();
                                }
                            });
                    });

                if let Some(target_idx) = jump_to {
                    self.go_to_move(target_idx);
                }
            });
    }
}
// === [BLOCK: 7A_POPUPS] ===
impl ChessApp {
    fn draw_popups(&mut self, ctx: &egui::Context) {
        if let Some((from, to)) = self.pending_promotion {
            egui::Window::new("Превращение пешки")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(MONOKAI_PANEL)
                        .stroke(egui::Stroke::new(2.0_f32, MONOKAI_PURPLE))
                        .inner_margin(16.0),
                )
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.colored_label(MONOKAI_FG, "Выберите фигуру:");
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let choices = [
                                (Piece::Queen, "Ферзь"),
                                (Piece::Rook, "Ладья"),
                                (Piece::Bishop, "Слон"),
                                (Piece::Knight, "Конь"),
                            ];
                            for (piece, name) in choices {
                                let label = format!("{} {}", piece_to_char(piece), name);
                                let btn = egui::Button::new(egui::RichText::new(label).size(18.0))
                                    .min_size(Vec2::new(105.0, 44.0));
                                if ui.add(btn).clicked() {
                                    self.execute_move(ChessMove::new(from, to, Some(piece)));
                                }
                            }
                        });
                    });
                });
        }

        if self.show_import {
            egui::Window::new("Вставить партию (PGN)")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(MONOKAI_PANEL)
                        .stroke(egui::Stroke::new(2.0_f32, MONOKAI_GREEN))
                        .inner_margin(16.0),
                )
                .show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.horizontal(|ui| {
                        ui.colored_label(MONOKAI_FG, "Текст партии (PGN):");
                        if ui.small_button("Вставить из буфера").clicked() {
                            if let Some(clip) = read_clipboard_text() {
                                self.import_text = clip;
                                self.import_error = None;
                            }
                        }
                    });
                    ui.add_space(6.0);

                    let edit = ui.add(
                        egui::TextEdit::multiline(&mut self.import_text)
                            .desired_rows(6)
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace),
                    );
                    // Автофокус на поле ввода при открытии
                    edit.request_focus();

                    if let Some(err) = &self.import_error {
                        ui.add_space(4.0);
                        ui.colored_label(MONOKAI_PINK, err);
                    }

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Загрузить").clicked() {
                            let text = self.import_text.clone();
                            match self.load_pgn_text(&text) {
                                Ok(()) => {
                                    self.show_import = false;
                                    self.import_error = None;
                                }
                                Err(e) => self.import_error = Some(e),
                            }
                        }
                        if ui.button("Отмена").clicked() {
                            self.show_import = false;
                            self.import_error = None;
                        }
                    });
                });
        }
    }
}
// === [BLOCK: 7B_BOARD_GRID] ===
impl eframe::App for ChessApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.show_import && self.pending_promotion.is_none() {
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) && self.view_index > 0 {
                self.go_to_move(self.view_index - 1);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight))
                && self.view_index + 1 < self.boards.len()
            {
                self.go_to_move(self.view_index + 1);
            }
        }

        self.draw_moves_panel(ctx);
        self.draw_popups(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(MONOKAI_BG))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        if ui.button("🔄 Новая партия").clicked() {
                            self.reset_game();
                        }
                        if ui.button("⇅ Перевернуть").clicked() {
                            self.flipped = !self.flipped;
                        }
                        let mute_label = if self.sound.muted {
                            "🔇 Звук выкл"
                        } else {
                            "🔊 Звук вкл"
                        };
                        if ui.button(mute_label).clicked() {
                            self.sound.muted = !self.sound.muted;
                        }
                        ui.separator();
                        ui.colored_label(MONOKAI_GREEN, status_text(self.current_board()));
                    });

                    ui.add_space(6.0);

                    let max_w = (ui.available_width() - 24.0).max(200.0);
                    let max_h = (ui.available_height() - 125.0).max(200.0);
                    let board_size = max_w.min(max_h);
                    let board = *self.current_board();

                    let top_side = if self.flipped { Color::White } else { Color::Black };
                    let bottom_side = !top_side;
                    draw_captured_bar(ui, &board, top_side, board_size);
                    ui.add_space(4.0);

                    let (response, painter) =
                        ui.allocate_painter(Vec2::splat(board_size), Sense::click());
                    let rect = response.rect;
                    let sq_size = board_size / 8.0;
                    let coord_font = FontId::monospace(sq_size * 0.19);
                    let last_mv = self.last_move();

                    let checked_king_sq = if board.checkers().popcnt() > 0 {
                        Some(board.king_square(board.side_to_move()))
                    } else {
                        None
                    };

                    for f in 0..8 {
                        for r in 0..8 {
                            let sq = Square::make_square(Rank::from_index(r), File::from_index(f));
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

                            if let Some((from_sq, to_sq)) = last_mv {
                                if sq == from_sq || sq == to_sq {
                                    painter.rect_filled(
                                        sq_rect,
                                        0.0,
                                        Color32::from_rgba_unmultiplied(230, 219, 116, 65),
                                    );
                                }
                            }

                            if checked_king_sq == Some(sq) {
                                painter.rect_filled(
                                    sq_rect,
                                    0.0,
                                    Color32::from_rgba_unmultiplied(249, 38, 114, 175),
                                );
                                painter.rect_stroke(
                                    sq_rect.shrink(1.5),
                                    0.0,
                                    egui::Stroke::new(3.0_f32, MONOKAI_PINK),
                                );
                            }

                            if self.marked_squares.contains(&sq) {
                                painter.rect_filled(
                                    sq_rect,
                                    0.0,
                                    Color32::from_rgba_unmultiplied(249, 38, 114, 130),
                                );
                            }

                            if self.selected == Some(sq) {
                                painter.rect_filled(
                                    sq_rect,
                                    0.0,
                                    Color32::from_rgba_unmultiplied(174, 129, 255, 110),
                                );
                            }

                            let coord_color = if is_light {
                                Color32::from_rgb(0x1e, 0x1f, 0x1c)
                            } else {
                                Color32::from_rgb(0x90, 0x8e, 0x7e)
                            };

                            let is_left_col = if self.flipped { f == 7 } else { f == 0 };
                            if is_left_col {
                                painter.text(
                                    sq_rect.min + Vec2::new(4.0, 3.0),
                                    egui::Align2::LEFT_TOP,
                                    ((b'1' + r as u8) as char).to_string(),
                                    coord_font.clone(),
                                    coord_color,
                                );
                            }

                            let is_bottom_row = if self.flipped { r == 7 } else { r == 0 };
                            if is_bottom_row {
                                painter.text(
                                    sq_rect.max - Vec2::new(4.0, 3.0),
                                    egui::Align2::RIGHT_BOTTOM,
                                    ((b'a' + f as u8) as char).to_string(),
                                    coord_font.clone(),
                                    coord_color,
                                );
                            }

                            if self.legal_moves.iter().any(|m| m.get_dest() == sq) {
                                let hint_color =
                                    Color32::from_rgba_unmultiplied(166, 226, 46, 200);
                                if board.piece_on(sq).is_some() {
                                    painter.circle_stroke(
                                        sq_rect.center(),
                                        sq_size * 0.42,
                                        egui::Stroke::new(4.0_f32, hint_color),
                                    );
                                } else {
                                    painter.circle_filled(
                                        sq_rect.center(),
                                        sq_size * 0.14,
                                        hint_color,
                                    );
                                }
                            }
                        }
                    }
// === [BLOCK: 8_PIECES_ARROWS_AND_MAIN] ===
                    for f in 0..8 {
                        for r in 0..8 {
                            let sq = Square::make_square(Rank::from_index(r), File::from_index(f));
                            if let Some(piece) = board.piece_on(sq) {
                                let (x, y) = self.sq_to_xy(sq, board_size);
                                let center = Pos2::new(
                                    rect.min.x + x + sq_size / 2.0,
                                    rect.min.y + y + sq_size / 2.0,
                                );
                                let side = board.color_on(sq).unwrap();
                                let ch = piece_to_char(piece);
                                let font = FontId::proportional(sq_size * 0.74);

                                let (fill, outline) = match side {
                                    Color::White => (MONOKAI_FG, Color32::from_rgb(0x10, 0x10, 0x10)),
                                    Color::Black => (Color32::from_rgb(0x10, 0x10, 0x10), MONOKAI_FG),
                                };

                                for (dx, dy) in [(-1.5_f32, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] {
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

                    // Отрисовка всех стрелок поверх фигур
                    let arrow_color = Color32::from_rgba_unmultiplied(
                        MONOKAI_ORANGE.r(),
                        MONOKAI_ORANGE.g(),
                        MONOKAI_ORANGE.b(),
                        205,
                    );
                    let flipped = self.flipped;
                    let sq_center = |sq: Square| {
                        let f = sq.get_file().to_index() as i32;
                        let r = sq.get_rank().to_index() as i32;
                        let (x, y) = if flipped {
                            ((7 - f) as f32 * sq_size, r as f32 * sq_size)
                        } else {
                            (f as f32 * sq_size, (7 - r) as f32 * sq_size)
                        };
                        Pos2::new(rect.min.x + x + sq_size / 2.0, rect.min.y + y + sq_size / 2.0)
                    };

                    for &(from_sq, to_sq) in &self.arrows {
                        draw_arrow(&painter, sq_center(from_sq), sq_center(to_sq), sq_size, arrow_color);
                    }
// === [BLOCK: 8B_MOUSE_AND_MAIN] ===
                    let (sec_pressed, sec_released, pointer_pos) = ctx.input(|i| {
                        (
                            i.pointer.button_pressed(egui::PointerButton::Secondary),
                            i.pointer.button_released(egui::PointerButton::Secondary),
                            i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()),
                        )
                    });

                    if sec_pressed {
                        if let Some(pos) = pointer_pos {
                            if rect.contains(pos) {
                                let rel = pos - rect.min;
                                self.right_drag_start = self.xy_to_sq(rel.x, rel.y, board_size);
                            }
                        }
                    }

                    if let Some(start_sq) = self.right_drag_start {
                        if let Some(pos) = pointer_pos {
                            let rel = pos - rect.min;
                            if let Some(curr_sq) = self.xy_to_sq(rel.x, rel.y, board_size) {
                                if curr_sq != start_sq {
                                    draw_arrow(
                                        &painter,
                                        sq_center(start_sq),
                                        sq_center(curr_sq),
                                        sq_size,
                                        arrow_color,
                                    );
                                }
                            }
                        }
                    }

                    if sec_released {
                        if let Some(pos) = pointer_pos {
                            if rect.contains(pos) {
                                let rel = pos - rect.min;
                                if let Some(end_sq) = self.xy_to_sq(rel.x, rel.y, board_size) {
                                    self.on_right_release(end_sq);
                                } else {
                                    self.right_drag_start = None;
                                }
                            } else {
                                self.right_drag_start = None;
                            }
                        } else {
                            self.right_drag_start = None;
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

                    ui.add_space(4.0);
                    draw_captured_bar(ui, &board, bottom_side, board_size);

                    ui.add_space(8.0);
                    ui.colored_label(
                        MONOKAI_COMMENT,
                        "ЛКМ — ход | ПКМ — стрелка/метка | ← → — листать ходы",
                    );
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    env_logger::init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(Vec2::new(960.0, 780.0))
            .with_min_inner_size(Vec2::new(560.0, 500.0))
            .with_icon(build_monokai_knight_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "chess-monokai",
        options,
        Box::new(|cc| Box::new(ChessApp::new(cc))),
    )
}