// SPDX-License-Identifier: MPL-2.0

//! Pictures on the terminal: which way they are drawn (kitty graphics,
//! Sixel, half blocks, not at all), the ones held for the conversation
//! shown and the logo, the rows they take in a layout, and what has to
//! be written to the terminal for them. Nothing else asks which
//! protocol is in use to show a picture.

use std::collections::{HashMap, HashSet, VecDeque};

use ratatui::{
    buffer::Buffer,
    style::{Color, Style},
    text::{Line, Span},
};

use crate::model::Preview;

/// How pictures are drawn in the conversation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Graphics {
    /// Sharp pictures through the kitty graphics protocol.
    Kitty,
    /// Sharp pictures as Sixel graphics.
    Sixel,
    /// Coloured half-block characters; works in any true-colour terminal.
    #[default]
    Blocks,
    Off,
}

impl Graphics {
    /// `auto` (or anything unknown) picks kitty graphics where supported.
    pub fn from_label(label: &str, kitty_supported: bool, sixel_supported: bool) -> Self {
        match label.trim() {
            "kitty" => Self::Kitty,
            "sixel" => Self::Sixel,
            "blocks" => Self::Blocks,
            "off" => Self::Off,
            _ if kitty_supported => Self::Kitty,
            _ if sixel_supported => Self::Sixel,
            _ => Self::Blocks,
        }
    }
}

/// A Sixel picture and the cells it fills on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub x: u16,
    pub y: u16,
    pub columns: u16,
    pub rows: u16,
    /// Which picture: its message's event id, or the logo's key.
    pub key: String,
    /// The message is selected (its background differs).
    pub selected: bool,
}

/// How a picture goes into a layout ([`Pictures::drawn`]).
pub enum Drawn {
    /// As these lines (placeholder cells for kitty, or half blocks).
    Lines(Vec<Line<'static>>),
    /// Painted over this many rows and columns kept free for it
    /// ([`Pictures::place`] says where, once all of them are in view).
    Painted { rows: usize, columns: usize },
}

/// How many bytes of pictures are kept at most for kitty's smaller
/// copies ([`Pictures::fit_kitty`]). A conversation's pictures are some
/// hundred KB each and stay until it is left, and a copy is asked for
/// only where the conversation is narrower than a picture.
const KITTY_KEPT_MAX: usize = 32 * 1024 * 1024;

#[derive(Debug)]
pub struct Pictures {
    /// The way in use: what the setting asks for and the terminal can do.
    pub graphics: Graphics,
    /// Whether the terminal can show pictures itself (kitty graphics).
    pub kitty_supported: bool,
    /// Whether the terminal is known to draw Sixel graphics.
    pub sixel_supported: bool,
    /// The rows the conversation has on screen (0: not known yet). A
    /// Sixel picture is painted only when all of it is in view: one
    /// taller than this is made smaller ([`fitted`]).
    pub view_rows: usize,
    /// The pictures held, by their message's event id (or the logo's key).
    previews: HashMap<String, Preview>,
    /// Those the terminal has a copy of (kitty), with its id there.
    kitty_ids: HashMap<String, u32>,
    next_kitty_id: u32,
    /// What those were made of, to send a picture again for a smaller
    /// box of cells ([`Pictures::fit_kitty`]). Not the logo's, which
    /// only shows where it fits. No more than `kitty_kept_max` bytes of
    /// them: past that the oldest go, and a picture whose bytes went is
    /// not made smaller any more (a copy it has stays as it is; without
    /// one a room narrower than it shows its left part).
    kitty_made_of: HashMap<String, Vec<u8>>,
    /// Their keys, the oldest first, and how many bytes they are.
    kitty_kept: VecDeque<String>,
    kitty_kept_bytes: usize,
    kitty_kept_max: usize,
    /// Smaller copies the terminal has of those: the size each was
    /// sent for last (columns, rows), and its id there.
    kitty_fitted: HashMap<String, ((usize, usize), u32)>,
    /// What is to be written to the terminal for such copies.
    kitty_to_write: String,
    /// Those made into Sixel sequences.
    sixel: HashMap<String, String>,
    /// What those were made of (the picture, its columns and rows), to
    /// make them again for another cell size: a Sixel picture has its
    /// size in pixels.
    sixel_made_of: HashMap<String, (Vec<u8>, usize, usize)>,
    /// Those of them made for a cell size that is no more: made again
    /// when they are painted next ([`Pictures::sixel_for`]).
    sixel_outdated: HashSet<String>,
    /// Smaller copies of those, for where the whole one has no room: the
    /// last size each was painted at (columns, rows), and its sequence.
    sixel_fitted: HashMap<String, ((usize, usize), String)>,
    /// The size of a terminal cell in pixels, for Sixel pictures.
    cell_px: (u16, u16),
    /// For which way of drawing (and cell size) the logo was made.
    logo_for: Option<(Graphics, (u16, u16))>,
    /// Where the frame being drawn wants Sixel pictures.
    placements: Vec<Placement>,
    /// The Sixel pictures painted on the terminal right now.
    painted: Vec<Placement>,
}

impl Default for Pictures {
    fn default() -> Self {
        Self {
            graphics: Graphics::default(),
            kitty_supported: false,
            sixel_supported: false,
            view_rows: 0,
            previews: HashMap::new(),
            kitty_ids: HashMap::new(),
            next_kitty_id: 1,
            kitty_made_of: HashMap::new(),
            kitty_kept: VecDeque::new(),
            kitty_kept_bytes: 0,
            kitty_kept_max: KITTY_KEPT_MAX,
            kitty_fitted: HashMap::new(),
            kitty_to_write: String::new(),
            sixel: HashMap::new(),
            sixel_made_of: HashMap::new(),
            sixel_outdated: HashSet::new(),
            sixel_fitted: HashMap::new(),
            cell_px: (10, 20),
            logo_for: None,
            placements: Vec::new(),
            painted: Vec::new(),
        }
    }
}

impl Pictures {
    /// Follow the picture setting (`auto`, `kitty`, `sixel`, `blocks`,
    /// `off`). Pictures loaded from now on are drawn that way.
    pub fn set_mode(&mut self, label: &str) {
        self.graphics = Graphics::from_label(label, self.kitty_supported, self.sixel_supported);
    }

    /// The terminal's cells have this size in pixels (Sixel pictures are
    /// made to fit them).
    /// When that changed (the terminal zoomed), the pictures are made
    /// again for it as they are painted next, and painted anew; the logo
    /// is made again by itself ([`Pictures::ensure_logo`]). Only those
    /// painted are made: a terminal that counts its padding can say
    /// another size now and then, while a drag goes on.
    pub fn set_cell_px(&mut self, cell_px: (u16, u16)) {
        if cell_px == self.cell_px {
            return;
        }
        self.cell_px = cell_px;
        self.sixel_outdated
            .extend(self.sixel_made_of.keys().cloned());
        self.sixel_fitted.clear();
        self.painted.clear();
    }

    /// Take a picture in, under `key`. Returns what to write to the
    /// terminal for it (kitty gets its copy).
    pub fn add(&mut self, key: String, mut preview: Preview) -> Option<String> {
        if self.graphics == Graphics::Off {
            return None;
        }
        let mut sequence = None;
        if !preview.png.is_empty() {
            // A picture under a key that had one: the terminal lets go
            // of the one before and of its smaller copy.
            let before = self.forget_kitty(&key);
            match self.graphics {
                Graphics::Sixel => {
                    if let Some(sixel) = crate::sixel::for_preview(
                        &preview.png,
                        preview.png_columns,
                        preview.png_rows,
                        self.cell_px,
                    ) {
                        self.sixel.insert(key.clone(), sixel);
                        self.sixel_outdated.remove(&key);
                        if key != crate::logo::KEY {
                            self.sixel_made_of.insert(
                                key.clone(),
                                (preview.png.clone(), preview.png_columns, preview.png_rows),
                            );
                        }
                    }
                }
                Graphics::Kitty => {
                    let id = self.next_kitty_id;
                    self.next_kitty_id += 1;
                    sequence = Some(crate::kitty::transmit(
                        id,
                        &preview.png,
                        preview.png_columns,
                        preview.png_rows,
                    ));
                    self.kitty_ids.insert(key.clone(), id);
                    if key != crate::logo::KEY {
                        self.keep_for_kitty(&key, preview.png.clone());
                    }
                }
                Graphics::Blocks | Graphics::Off => {}
            }
            if !before.is_empty() {
                sequence = Some(before + sequence.as_deref().unwrap_or_default());
            }
        }
        // The terminal has its copy now (or does not want one).
        preview.png = Vec::new();
        self.previews.insert(key, preview);
        sequence
    }

    /// Keep what the picture under `key` was made of, for a smaller copy
    /// of it, and let the oldest kept go where that is more than may be
    /// (one that alone is more is not kept, and the others stay).
    fn keep_for_kitty(&mut self, key: &str, png: Vec<u8>) {
        if png.len() > self.kitty_kept_max {
            return;
        }
        self.kitty_kept_bytes += png.len();
        self.kitty_made_of.insert(key.to_owned(), png);
        self.kitty_kept.push_back(key.to_owned());
        while self.kitty_kept_bytes > self.kitty_kept_max {
            let Some(oldest) = self.kitty_kept.pop_front() else {
                break;
            };
            if let Some(png) = self.kitty_made_of.remove(&oldest) {
                self.kitty_kept_bytes -= png.len();
            }
        }
    }

    /// Forget what kitty has of the picture under `key`: the picture, its
    /// smaller copy, what it was made of. Returns what to write to the
    /// terminal so that it lets go of them.
    fn forget_kitty(&mut self, key: &str) -> String {
        if let Some(png) = self.kitty_made_of.remove(key) {
            self.kitty_kept_bytes -= png.len();
            self.kitty_kept.retain(|kept| kept != key);
        }
        let whole = self.kitty_ids.remove(key);
        let copy = self.kitty_fitted.remove(key).map(|(_, id)| id);
        whole
            .into_iter()
            .chain(copy)
            .map(crate::kitty::delete)
            .collect()
    }

    /// Let go of the conversation's pictures (the logo stays). Returns
    /// what to write to the terminal so that it lets go of its copies.
    pub fn clear(&mut self) -> Vec<String> {
        let logo = crate::logo::KEY;
        self.previews.retain(|key, _| key == logo);
        self.sixel.retain(|key, _| key == logo);
        self.sixel_made_of.clear();
        self.sixel_outdated.clear();
        self.sixel_fitted.clear();
        let gone: Vec<String> = self
            .kitty_ids
            .keys()
            .filter(|key| *key != logo)
            .cloned()
            .collect();
        // The smaller copies go with them; one not written yet is not
        // written any more.
        self.kitty_made_of.clear();
        self.kitty_kept.clear();
        self.kitty_kept_bytes = 0;
        self.kitty_to_write.clear();
        let copies: Vec<u32> = self.kitty_fitted.drain().map(|(_, (_, id))| id).collect();
        gone.iter()
            .filter_map(|key| self.kitty_ids.remove(key))
            .chain(copies)
            .map(crate::kitty::delete)
            .collect()
    }

    /// Have the logo of the start screen ready, made for how pictures are
    /// drawn now (again when that changed). Nothing when pictures are
    /// off: the start screen shows the text moth then. Returns what to
    /// write to the terminal for it.
    pub fn ensure_logo(&mut self) -> Option<String> {
        let now = (self.graphics, self.cell_px);
        if self.graphics == Graphics::Off || self.logo_for == Some(now) {
            return None;
        }
        self.logo_for = Some(now);
        let key = crate::logo::KEY;
        self.previews.remove(key);
        self.sixel.remove(key);
        let stale = self.kitty_ids.remove(key).map(crate::kitty::delete);
        let fresh = crate::logo::preview(self.graphics == Graphics::Kitty)
            .and_then(|preview| self.add(key.to_owned(), preview));
        match (stale, fresh) {
            (Some(stale), Some(fresh)) => Some(stale + fresh.as_str()),
            (stale, fresh) => stale.or(fresh),
        }
    }

    /// The rows and columns the picture under `key` takes.
    pub fn size(&self, key: &str) -> Option<(usize, usize)> {
        let preview = self.previews.get(key)?;
        Some(match self.graphics {
            Graphics::Kitty | Graphics::Sixel => (preview.png_rows, preview.png_columns),
            Graphics::Blocks | Graphics::Off => (preview.rows(), preview.width),
        })
    }

    /// The picture under `key` for a layout with room for `max_width`
    /// cells of it. Lines are indented by two cells, as in a message.
    pub fn drawn(&self, key: &str, max_width: usize) -> Option<Drawn> {
        let preview = self.previews.get(key)?;
        // (Only while Sixel is what is drawn with: after the setting
        // changed, a picture made for it earlier is drawn the new way.)
        if self.graphics == Graphics::Sixel && self.sixel.contains_key(key) {
            let whole = (preview.png_columns, preview.png_rows);
            // A picture whose original is kept is made smaller where the
            // whole one has no room (the logo only shows where it fits).
            let size = if self.sixel_made_of.contains_key(key) {
                fitted(whole, max_width, rows_for_picture(self.view_rows))
            } else {
                let fits =
                    whole.0 <= max_width && (self.view_rows == 0 || whole.1 <= self.view_rows);
                fits.then_some(whole)
            };
            if let Some((columns, rows)) = size {
                return Some(Drawn::Painted { rows, columns });
            }
        }
        Some(Drawn::Lines(match self.kitty_ids.get(key) {
            Some(id) => {
                // Wider than its room: the smaller copy made for this
                // room, all of it. (Where none was made, as for a layout
                // that is not drawn, the picture's left part.)
                let whole = (preview.png_columns, preview.png_rows);
                let smaller = kitty_fitted(whole, max_width).filter(|size| *size != whole);
                match (smaller, self.kitty_fitted.get(key)) {
                    (Some(size), Some((made, copy))) if size == *made => {
                        placeholder_lines(size, *copy, max_width)
                    }
                    _ => placeholder_lines(whole, *id, max_width),
                }
            }
            None => block_lines(preview, max_width),
        }))
    }

    /// A layout with room for `max_width` cells of a picture is about
    /// to be made: kitty gets a smaller copy of each picture that is
    /// wider. It draws a picture into the box of cells it was sent for
    /// (all of it, with its shape kept), and placeholder cells only say
    /// which cell of that box each is: fewer of them show a part of the
    /// picture, never a smaller one. So a picture goes once more, under
    /// an id of its own, for the box it has room for; one copy each, for
    /// the size laid out last. [`Pictures::take_kitty`] has what to
    /// write for it.
    pub fn fit_kitty(&mut self, max_width: usize) {
        for (key, png) in &self.kitty_made_of {
            let Some(preview) = self.previews.get(key) else {
                continue;
            };
            let whole = (preview.png_columns, preview.png_rows);
            let Some(size) = kitty_fitted(whole, max_width).filter(|size| *size != whole) else {
                continue;
            };
            let before = self.kitty_fitted.get(key);
            if before.is_some_and(|(made, _)| *made == size) {
                continue;
            }
            if let Some((_, id)) = before {
                self.kitty_to_write.push_str(&crate::kitty::delete(*id));
            }
            let id = self.next_kitty_id;
            self.next_kitty_id += 1;
            self.kitty_to_write
                .push_str(&crate::kitty::transmit(id, png, size.0, size.1));
            self.kitty_fitted.insert(key.clone(), (size, id));
        }
    }

    /// What to write to the terminal for the copies [`Pictures::fit_kitty`]
    /// made, before the frame that shows them is written: its cells name
    /// them.
    pub fn take_kitty(&mut self) -> Option<String> {
        (!self.kitty_to_write.is_empty()).then(|| std::mem::take(&mut self.kitty_to_write))
    }

    /// What a layout with pictures in it depends on, of this: when it
    /// changes, they have to be laid out anew.
    pub fn made_of(&self) -> (Graphics, usize, usize, usize, (u16, u16), usize) {
        (
            self.graphics,
            self.previews.len(),
            self.kitty_ids.len(),
            self.sixel.len(),
            self.cell_px,
            self.view_rows,
        )
    }

    /// The terminal wiped its screen (it was resized): what was painted
    /// on it is gone, and is painted again with the next frame.
    pub fn wiped(&mut self) {
        self.painted.clear();
    }

    /// A new frame is drawn: nothing is placed yet.
    pub fn start_frame(&mut self) {
        self.placements.clear();
    }

    /// The frame being drawn keeps these cells free for a painted picture.
    pub fn place(&mut self, placement: Placement) {
        self.placements.push(placement);
    }

    /// Whether the cell at (`x`, `y`) is kept for a picture this frame:
    /// one placed for Sixel, or one of kitty's placeholders (`symbol`).
    /// Drawing a cell of it again in another style would wipe the Sixel
    /// picture's pixels there unseen, or show another of kitty's.
    pub fn holds(&self, x: u16, y: u16, symbol: &str) -> bool {
        crate::kitty::is_placeholder(symbol)
            || self.placements.iter().any(|placement| {
                (placement.x..placement.x + placement.columns).contains(&x)
                    && (placement.y..placement.y + placement.rows).contains(&y)
            })
    }

    /// The placements of the frame just drawn into `buffer` that can be
    /// painted: those whose cells are all blank (nothing covers them).
    pub fn visible(&self, buffer: &Buffer) -> Vec<Placement> {
        let free = |placement: &Placement| {
            (placement.y..placement.y + placement.rows).all(|y| {
                (placement.x..placement.x + placement.columns)
                    .all(|x| buffer.cell((x, y)).is_some_and(|cell| cell.symbol() == " "))
            })
        };
        self.placements
            .iter()
            .filter(|placement| free(placement))
            .cloned()
            .collect()
    }

    /// Whether the painted pictures are no longer the `visible` ones.
    /// Sixel pictures sit on top of the text: then the screen is to be
    /// wiped, drawn again, and [`Pictures::paint`]ed.
    pub fn stale(&self, visible: &[Placement]) -> bool {
        // Also once after Sixel was switched off, to wipe what it painted.
        (self.graphics == Graphics::Sixel || !self.painted.is_empty()) && self.painted != visible
    }

    /// What to write to the terminal to paint `visible` onto a frame
    /// freshly drawn; the cursor stays where the frame put it.
    pub fn paint(&mut self, visible: Vec<Placement>) -> String {
        let mut out = String::from("\x1b7");
        for placement in &visible {
            if let Some(sixel) = self.sixel_for(placement) {
                out.push_str(&format!("\x1b[{};{}H", placement.y + 1, placement.x + 1));
                out.push_str(sixel);
            }
        }
        out.push_str("\x1b8");
        self.painted = visible;
        out
    }

    /// The Sixel sequence for a placement: the whole picture, or a copy
    /// made for the smaller size it was laid out at (made once per size).
    fn sixel_for(&mut self, placement: &Placement) -> Option<&String> {
        let key = &placement.key;
        let size = (usize::from(placement.columns), usize::from(placement.rows));
        let whole = self
            .previews
            .get(key)
            .map(|preview| (preview.png_columns, preview.png_rows));
        if whole == Some(size) || !self.sixel_made_of.contains_key(key) {
            if self.sixel_outdated.remove(key)
                && let Some((png, columns, rows)) = self.sixel_made_of.get(key)
            {
                match crate::sixel::for_preview(png, *columns, *rows, self.cell_px) {
                    Some(sixel) => self.sixel.insert(key.clone(), sixel),
                    None => self.sixel.remove(key),
                };
            }
            return self.sixel.get(key);
        }
        if self
            .sixel_fitted
            .get(key)
            .is_none_or(|(made, _)| *made != size)
        {
            let (png, _, _) = &self.sixel_made_of[key];
            let sixel = crate::sixel::for_preview(png, size.0, size.1, self.cell_px)?;
            self.sixel_fitted.insert(key.clone(), (size, sixel));
        }
        self.sixel_fitted.get(key).map(|(_, sixel)| sixel)
    }

    /// What to write to the terminal when mothrix leaves it: kitty lets
    /// go of what it was sent, also after the setting changed to another
    /// way of drawing (its copies are still there).
    pub fn leave(&self) -> Option<String> {
        let sent = !self.kitty_ids.is_empty() || !self.kitty_fitted.is_empty();
        (sent || self.graphics == Graphics::Kitty).then(crate::kitty::delete_all)
    }
}

/// The rows of the conversation in view (0: not known) that a picture
/// may fill: as many as leave room for what comes with it when its
/// message is selected (the name, a caption, the actions below), so that
/// all of it can be in view at once.
fn rows_for_picture(view_rows: usize) -> usize {
    const AROUND: usize = 3;
    if view_rows == 0 {
        0
    } else {
        view_rows.saturating_sub(AROUND).max(1)
    }
}

/// The columns and rows a Sixel picture of `whole` (columns, rows) takes
/// where `max_width` columns and `view_rows` rows (0: any) are there: all
/// of it, or both made smaller by the same factor until it fits (its
/// pixels are scaled into them with their shape kept: [`crate::sixel`]).
/// Never less than a cell; nothing where there is no column at all.
fn fitted(whole: (usize, usize), max_width: usize, view_rows: usize) -> Option<(usize, usize)> {
    let (columns, rows) = whole;
    if columns == 0 || rows == 0 || max_width == 0 {
        return None;
    }
    let mut scale = (max_width as f64 / columns as f64).min(1.0);
    if view_rows > 0 {
        scale = scale.min(view_rows as f64 / rows as f64);
    }
    if scale >= 1.0 {
        return Some(whole);
    }
    let smaller = |count: usize| ((count as f64 * scale).floor() as usize).max(1);
    Some((smaller(columns), smaller(rows)))
}

/// The columns and rows of the box a kitty picture of `whole` is shown
/// in where `max_width` columns are there: its own, or both made smaller
/// by the same factor ([`fitted`]) until it is no wider, and no wider
/// than placeholders can say. A picture with room is never made smaller
/// (one wider than placeholders can say shows what they can).
fn kitty_fitted(whole: (usize, usize), max_width: usize) -> Option<(usize, usize)> {
    if whole.0 <= max_width {
        return Some(whole);
    }
    fitted(whole, max_width.min(crate::kitty::MAX_CELLS), 0)
}

/// Reserve the cells for a picture the terminal draws itself (kitty
/// graphics), sent for a box of `size` (columns, rows): each cell holds
/// a placeholder that names the picture (by its colour) and which part
/// of it belongs there.
fn placeholder_lines(size: (usize, usize), id: u32, max_width: usize) -> Vec<Line<'static>> {
    let columns = size.0.min(max_width).min(crate::kitty::MAX_CELLS);
    let (r, g, b) = crate::kitty::id_color(id);
    let style = Style::new().fg(Color::Rgb(r, g, b));
    (0..size.1.min(crate::kitty::MAX_CELLS))
        .map(|row| {
            let mut spans = vec![Span::raw("  ")];
            spans.extend(
                (0..columns)
                    .map(|column| Span::styled(crate::kitty::placeholder(row, column), style)),
            );
            Line::from(spans)
        })
        .collect()
}

/// Draw a picture with half-block characters: each cell shows the upper
/// pixel as foreground and the lower one as background of `▀`.
fn block_lines(preview: &Preview, max_width: usize) -> Vec<Line<'static>> {
    let width = preview.width.min(max_width);
    let visible = |pixel: [u8; 4]| pixel[3] >= 128;
    let color = |pixel: [u8; 4]| Color::Rgb(pixel[0], pixel[1], pixel[2]);
    (0..preview.rows())
        .map(|row| {
            let mut spans = vec![Span::raw("  ")];
            for x in 0..width {
                let top = preview.pixel(x, row * 2);
                let bottom = preview.pixel(x, row * 2 + 1);
                spans.push(match (visible(top), visible(bottom)) {
                    (true, true) => {
                        Span::styled("▀", Style::new().fg(color(top)).bg(color(bottom)))
                    }
                    (true, false) => Span::styled("▀", Style::new().fg(color(top))),
                    (false, true) => Span::styled("▄", Style::new().fg(color(bottom))),
                    (false, false) => Span::raw(" "),
                });
            }
            Line::from(spans)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ratatui::layout::Rect;

    use super::*;

    fn preview() -> Preview {
        Preview {
            width: 2,
            height: 2,
            pixels: vec![[1, 2, 3, 255]; 4],
            png: b"png".to_vec(),
            png_columns: 6,
            png_rows: 2,
        }
    }

    fn pictures(graphics: Graphics) -> Pictures {
        Pictures {
            graphics,
            ..Pictures::default()
        }
    }

    fn text(drawn: Option<Drawn>) -> Vec<String> {
        match drawn {
            Some(Drawn::Lines(lines)) => lines.iter().map(ToString::to_string).collect(),
            _ => panic!("lines"),
        }
    }

    #[test]
    fn half_blocks_need_nothing_of_the_terminal() {
        let mut pictures = pictures(Graphics::Blocks);
        assert_eq!(pictures.add("$a".into(), preview()), None);
        assert_eq!(pictures.size("$a"), Some((1, 2)));
        assert_eq!(text(pictures.drawn("$a", 40)), ["  ▀▀"]);
        // No wider than there is room.
        assert_eq!(text(pictures.drawn("$a", 1)), ["  ▀"]);
        assert!(pictures.drawn("$other", 40).is_none());
        assert!(pictures.clear().is_empty());
        assert!(pictures.drawn("$a", 40).is_none());
        assert_eq!(pictures.leave(), None);
    }

    #[test]
    fn pictures_switched_off_are_not_kept() {
        let mut pictures = pictures(Graphics::Off);
        assert_eq!(pictures.add("$a".into(), preview()), None);
        assert!(pictures.drawn("$a", 40).is_none());
        assert_eq!(pictures.ensure_logo(), None);
    }

    #[test]
    fn kitty_gets_each_picture_once_and_is_told_to_let_go() {
        let mut pictures = pictures(Graphics::Kitty);
        let first = pictures.add("$a".into(), preview()).expect("sent");
        assert!(first.contains("i=1,c=6,r=2"), "{first:?}");
        let second = pictures.add("$b".into(), preview()).expect("sent");
        assert!(second.contains("i=2,"), "{second:?}");
        assert_eq!(pictures.size("$a"), Some((2, 6)));
        // Placeholder cells: two rows of six.
        let rows = text(pictures.drawn("$a", 40));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].matches('\u{10EEEE}').count(), 6);

        // The logo stays through a change of room.
        let logo = pictures.ensure_logo();
        assert!(logo.is_some_and(|sequence| sequence.contains("i=3,")));
        assert_eq!(pictures.ensure_logo(), None);
        let mut gone = pictures.clear();
        gone.sort();
        assert_eq!(gone, [crate::kitty::delete(1), crate::kitty::delete(2)]);
        assert!(pictures.drawn("$a", 40).is_none());
        assert!(pictures.drawn(crate::logo::KEY, 200).is_some());
        assert_eq!(pictures.ensure_logo(), None);
        assert_eq!(pictures.leave(), Some(crate::kitty::delete_all()));

        // Another way of drawing: the logo is made anew, the old one goes.
        pictures.graphics = Graphics::Blocks;
        assert_eq!(pictures.ensure_logo(), Some(crate::kitty::delete(3)));
    }

    /// The id (as kitty reads it from the cells' colour) and the size
    /// in rows and columns of placeholder lines.
    fn placeholders(drawn: Option<Drawn>) -> (Vec<Color>, usize, usize) {
        let Some(Drawn::Lines(lines)) = drawn else {
            panic!("lines");
        };
        let cells = |line: &Line<'static>| -> Vec<Span<'static>> {
            let pieces = line.spans.iter();
            pieces
                .filter(|span| crate::kitty::is_placeholder(&span.content))
                .cloned()
                .collect()
        };
        let mut colours: Vec<Color> = lines
            .iter()
            .flat_map(cells)
            .filter_map(|span| span.style.fg)
            .collect();
        colours.dedup();
        (colours, lines.len(), cells(&lines[0]).len())
    }

    #[test]
    fn kitty_shows_a_picture_wider_than_its_room_whole_and_smaller() {
        let mut pictures = pictures(Graphics::Kitty);
        let wide = Preview {
            png_columns: 60,
            png_rows: 18,
            ..preview()
        };
        let sent = pictures.add("$a".into(), wide).expect("sent");
        assert!(sent.contains("i=1,c=60,r=18"), "{sent:?}");
        let of = |id: u32| {
            let (r, g, b) = crate::kitty::id_color(id);
            vec![Color::Rgb(r, g, b)]
        };

        // Room enough: as it was sent, and nothing more is.
        pictures.fit_kitty(80);
        assert_eq!(pictures.take_kitty(), None);
        assert_eq!(placeholders(pictures.drawn("$a", 80)), (of(1), 18, 60));
        pictures.fit_kitty(60);
        assert_eq!(pictures.take_kitty(), None);
        assert_eq!(placeholders(pictures.drawn("$a", 60)), (of(1), 18, 60));

        // Half the room: the terminal gets it once more, for a box of
        // half the columns and rows, into which it fits all of it; the
        // cells name that copy, and each its place in the smaller box.
        pictures.fit_kitty(30);
        let copy = pictures.take_kitty().expect("a smaller copy");
        assert_eq!(copy, crate::kitty::transmit(2, b"png", 30, 9));
        assert_eq!(placeholders(pictures.drawn("$a", 30)), (of(2), 9, 30));
        let Some(Drawn::Lines(lines)) = pictures.drawn("$a", 30) else {
            panic!("lines");
        };
        let last = lines[8].spans.last().map(|span| span.content.to_string());
        assert_eq!(last, Some(crate::kitty::placeholder(8, 29)));
        // Once per size.
        pictures.fit_kitty(30);
        assert_eq!(pictures.take_kitty(), None);

        // Another width: the copy before goes, one for it comes.
        pictures.fit_kitty(20);
        let copy = pictures.take_kitty().expect("another copy");
        assert_eq!(
            copy,
            crate::kitty::delete(2) + crate::kitty::transmit(3, b"png", 20, 6).as_str()
        );
        assert_eq!(placeholders(pictures.drawn("$a", 20)), (of(3), 6, 20));
        // With room again it is the whole one.
        pictures.fit_kitty(80);
        assert_eq!(pictures.take_kitty(), None);
        assert_eq!(placeholders(pictures.drawn("$a", 80)), (of(1), 18, 60));

        // A width nothing was made for (a layout that is not drawn):
        // its left part, as far as there is room.
        assert_eq!(placeholders(pictures.drawn("$a", 45)), (of(1), 18, 45));

        // Leaving the room lets go of the copy too.
        let mut gone = pictures.clear();
        gone.sort();
        assert_eq!(gone, [crate::kitty::delete(1), crate::kitty::delete(3)]);
        pictures.fit_kitty(20);
        assert_eq!(pictures.take_kitty(), None);
    }

    #[test]
    fn what_kitty_s_pictures_were_made_of_is_kept_up_to_a_limit_the_oldest_going_first() {
        let mut pictures = pictures(Graphics::Kitty);
        pictures.kitty_kept_max = 250;
        let wide = |bytes: usize| Preview {
            png: vec![7; bytes],
            png_columns: 60,
            png_rows: 18,
            ..preview()
        };
        pictures.add("$a".into(), wide(100));
        pictures.add("$b".into(), wide(100));
        assert_eq!(pictures.kitty_kept_bytes, 200);
        // One more is over the limit: the oldest one's bytes go.
        pictures.add("$c".into(), wide(100));
        assert_eq!(pictures.kitty_kept_bytes, 200);
        let mut kept: Vec<&str> = pictures.kitty_made_of.keys().map(String::as_str).collect();
        kept.sort();
        assert_eq!(kept, ["$b", "$c"]);
        assert_eq!(pictures.kitty_kept, ["$b", "$c"]);
        // That one is still shown, but not made smaller: its left part.
        pictures.fit_kitty(30);
        let copies = pictures.take_kitty().expect("copies of the two kept");
        assert_eq!(copies.matches("c=30,r=9").count(), 2, "{copies:?}");
        let (r, g, b) = crate::kitty::id_color(1);
        assert_eq!(
            placeholders(pictures.drawn("$a", 30)),
            (vec![Color::Rgb(r, g, b)], 18, 30)
        );
        assert_eq!(placeholders(pictures.drawn("$b", 30)).1, 9);
        // One larger than all that may be kept is not kept at all, and
        // the others stay.
        pictures.add("$d".into(), wide(300));
        assert_eq!(pictures.kitty_kept_bytes, 200);
        assert_eq!(pictures.kitty_kept, ["$b", "$c"]);
        pictures.add("$e".into(), wide(100));
        assert_eq!(pictures.kitty_kept_bytes, 200);
        assert_eq!(pictures.kitty_kept, ["$c", "$e"]);
        // Leaving the room: nothing is counted any more.
        pictures.clear();
        assert_eq!(pictures.kitty_kept_bytes, 0);
        assert!(pictures.kitty_kept.is_empty());
        // What is kept without being told otherwise.
        assert_eq!(Pictures::default().kitty_kept_max, 32 * 1024 * 1024);
    }

    #[test]
    fn a_picture_that_comes_again_under_its_key_takes_the_place_of_the_one_before() {
        let mut pictures = pictures(Graphics::Kitty);
        let wide = |bytes: usize| Preview {
            png: vec![7; bytes],
            png_columns: 60,
            png_rows: 18,
            ..preview()
        };
        pictures.add("$a".into(), wide(100));
        pictures.fit_kitty(30);
        assert!(pictures.take_kitty().is_some());
        // Again: the terminal lets go of the first and of its smaller
        // copy before it gets the new one, and only that one is counted.
        let again = pictures.add("$a".into(), wide(40)).expect("sent");
        let gone = crate::kitty::delete(1) + crate::kitty::delete(2).as_str();
        assert!(again.starts_with(&gone), "{again:?}");
        assert!(again.contains("i=3,c=60,r=18"), "{again:?}");
        assert_eq!(pictures.kitty_kept_bytes, 40);
        assert_eq!(pictures.kitty_kept, ["$a"]);
        assert!(pictures.kitty_fitted.is_empty());
        // A copy is made of the new one.
        pictures.fit_kitty(30);
        let copy = pictures.take_kitty().expect("a copy of the new one");
        assert_eq!(copy, crate::kitty::transmit(4, &[7; 40], 30, 9));
        let mut gone = pictures.clear();
        gone.sort();
        assert_eq!(gone, [crate::kitty::delete(3), crate::kitty::delete(4)]);
    }

    #[test]
    fn kitty_is_told_to_let_go_at_the_end_of_whatever_it_was_sent() {
        // Sent as kitty graphics, then the setting changed: its copies
        // are still in the terminal.
        let mut pictures = pictures(Graphics::Kitty);
        pictures.add("$a".into(), preview());
        pictures.graphics = Graphics::Blocks;
        assert_eq!(pictures.leave(), Some(crate::kitty::delete_all()));
        // Nothing of it left (the room was left): nothing to say.
        pictures.clear();
        assert_eq!(pictures.leave(), None);
    }

    #[test]
    fn a_smaller_copy_never_sent_is_not_sent_after_its_room_was_left() {
        let mut pictures = pictures(Graphics::Kitty);
        let wide = Preview {
            png_columns: 60,
            png_rows: 18,
            ..preview()
        };
        pictures.add("$a".into(), wide);
        pictures.fit_kitty(30);
        pictures.clear();
        assert_eq!(pictures.take_kitty(), None);
    }

    #[test]
    fn a_sixel_picture_is_made_again_for_another_cell_size() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(60, 40, image::Rgba([200, 30, 30, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut pictures = pictures(Graphics::Sixel);
        pictures.add("$a".into(), Preview { png, ..preview() });
        let before = pictures.sixel["$a"].clone();
        let placement = Placement {
            key: "$a".into(),
            x: 0,
            y: 0,
            columns: 6,
            rows: 2,
            selected: false,
        };
        pictures.painted = vec![placement.clone()];
        // Zoomed out: smaller cells, a smaller picture in the same cells,
        // made as it is painted next (not for every size said meanwhile).
        pictures.set_cell_px((9, 18));
        pictures.set_cell_px((8, 16));
        assert!(pictures.painted.is_empty(), "painted again");
        assert_eq!(pictures.sixel["$a"], before);
        let painted = pictures.paint(vec![placement.clone()]);
        let after = pictures.sixel["$a"].clone();
        assert_ne!(after, before);
        assert!(painted.contains(&after));
        // Once.
        pictures.paint(vec![placement]);
        assert!(pictures.sixel_outdated.is_empty());
        pictures.clear();
        assert!(pictures.sixel_made_of.is_empty());
    }

    #[test]
    fn a_picture_with_no_room_for_all_of_it_is_made_smaller_with_its_shape() {
        // Room enough: all of it.
        assert_eq!(fitted((60, 18), 80, 30), Some((60, 18)));
        assert_eq!(fitted((60, 18), 60, 0), Some((60, 18)));
        // Half the width: half of each.
        assert_eq!(fitted((60, 18), 30, 30), Some((30, 9)));
        // Too tall for the rows in view.
        assert_eq!(fitted((20, 18), 80, 9), Some((10, 9)));
        // Both: whichever leaves less.
        assert_eq!(fitted((60, 18), 45, 6), Some((20, 6)));
        // Never less than a cell, nothing without a column.
        assert_eq!(fitted((60, 2), 20, 30), Some((20, 1)));
        assert_eq!(fitted((60, 18), 0, 30), None);
    }

    #[test]
    fn a_sixel_picture_is_painted_smaller_where_all_of_it_has_no_room() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(60, 40, image::Rgba([200, 30, 30, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut pictures = pictures(Graphics::Sixel);
        pictures.view_rows = 30;
        // Too tall for the rows in view, with its name and actions.
        pictures.add(
            "$tall".into(),
            Preview {
                png: png.clone(),
                png_columns: 30,
                png_rows: 30,
                ..preview()
            },
        );
        assert!(matches!(
            pictures.drawn("$tall", 80),
            Some(Drawn::Painted {
                rows: 27,
                columns: 27
            })
        ));
        assert_eq!(rows_for_picture(2), 1);
        assert_eq!(rows_for_picture(0), 0);
        let preview = Preview {
            png,
            png_columns: 30,
            png_rows: 10,
            ..preview()
        };
        pictures.add("$a".into(), preview);
        assert!(matches!(
            pictures.drawn("$a", 15),
            Some(Drawn::Painted {
                rows: 5,
                columns: 15
            })
        ));
        let placement = |columns: u16, rows: u16| Placement {
            x: 2,
            y: 1,
            columns,
            rows,
            key: "$a".into(),
            selected: false,
        };
        let whole = pictures.paint(vec![placement(30, 10)]);
        assert!(whole.contains(&pictures.sixel["$a"]));
        // Painted at its smaller size: a copy made for it, once.
        let smaller = pictures.paint(vec![placement(15, 5)]);
        assert_ne!(smaller, whole);
        assert!(smaller.contains("\"1;1;150;100"), "{smaller:?}");
        assert_eq!(pictures.paint(vec![placement(15, 5)]), smaller);
        assert_eq!(pictures.sixel_fitted.len(), 1);
        // Another cell size: made again when it is painted next.
        pictures.set_cell_px((8, 16));
        assert!(pictures.sixel_fitted.is_empty());
        pictures.paint(vec![placement(15, 5)]);
        assert_eq!(pictures.sixel_fitted["$a"].0, (15, 5));
        pictures.clear();
        assert!(pictures.sixel_fitted.is_empty());
    }

    #[test]
    fn sixel_pictures_are_painted_where_nothing_covers_them() {
        let mut pictures = pictures(Graphics::Sixel);
        // A picture that is a Sixel sequence already.
        pictures.previews.insert("$a".into(), preview());
        pictures.sixel.insert("$a".into(), "SIXEL".into());
        assert!(matches!(
            pictures.drawn("$a", 6),
            Some(Drawn::Painted {
                rows: 2,
                columns: 6
            })
        ));
        // Too wide for the room there is, and without its original to
        // make a smaller one of (as the logo): half blocks instead.
        assert!(matches!(pictures.drawn("$a", 5), Some(Drawn::Lines(_))));

        let placement = |x: u16, key: &str| Placement {
            x,
            y: 1,
            columns: 6,
            rows: 2,
            key: key.into(),
            selected: false,
        };
        let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 5));
        pictures.start_frame();
        pictures.place(placement(2, "$a"));
        pictures.place(placement(20, "$a"));
        // Something (a popup) is drawn into the second one's cells.
        buffer.set_string(22, 2, "x", Style::new());
        let visible = pictures.visible(&buffer);
        assert_eq!(visible, [placement(2, "$a")]);
        // Their cells are kept for them, and only theirs.
        assert!(pictures.holds(2, 1, " ") && pictures.holds(7, 2, " "));
        assert!(!pictures.holds(8, 1, " ") && !pictures.holds(2, 3, " "));

        assert!(pictures.stale(&visible));
        assert_eq!(pictures.paint(visible.clone()), "\x1b7\x1b[2;3HSIXEL\x1b8");
        assert!(!pictures.stale(&visible), "painted: nothing to do");
        // It scrolled out of view: the screen is to be wiped.
        pictures.start_frame();
        assert!(pictures.stale(&pictures.visible(&buffer)));

        // Without Sixel nothing is ever painted over the text.
        pictures.graphics = Graphics::Blocks;
        assert!(!pictures.stale(&[placement(2, "$a")]));
    }
}
