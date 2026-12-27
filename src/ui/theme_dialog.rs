//! The dialog frame every window of the app uses (`theme::modal`), moved out of theme.rs by v6 RS: the prototype's frame
//! (`#semi-dialog`): a header row with the title, a subtitle and buttons, a ghost ✕, a rule under it, over the `.pv-scrim` tint.

use crate::ui::theme::*;
use eframe::egui::{self, Color32, FontId};
/// The area dialogs may use, or the whole window before the first frame has set it.
pub fn dialog_area(ctx: &egui::Context) -> egui::Rect {
    ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("dialog_area"))).filter(|r| r.width() > 1.0 && r.height() > 1.0).unwrap_or_else(|| ctx.content_rect())
}

/// The heights of a dialog in an area of a given height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogLayout {
    /// The tallest the whole dialog (title bar, middle, footer, frame) may be.
    pub max_total_h: f32,
    /// The tallest the content under the title bar may be (middle + footer).
    pub max_content_h: f32,
    /// The tallest the scrolling middle may be.
    pub body_max_h: f32,
}

/// What a dialog's frame and header row add to its content (the header row, the margin above and below the content, and a
/// little slack). The real value is measured after the dialog's first frame and replaces this.
pub fn dialog_overhead_estimate() -> f32 {
    DIALOG_HEADER_H + 2.0 * SPACE_M + DIALOG_TITLE_SLACK
}
pub const DIALOG_TITLE_SLACK: f32 = 8.0;
/// A footer line is left out when fewer pixels than this are free for it.
pub const DIALOG_NOTE_MIN_W: f32 = 60.0;
/// Room egui keeps on each side of a window title for its buttons.
pub const DIALOG_TITLE_BUTTON_W: f32 = 28.0;

/// Pure layout of a dialog: `bounds_h` is the height of the area it may use (already shrunk by
/// `DIALOG_EDGE`), `overhead` what the frame and title bar add to the content, `footer_h` the
/// footer's measured height (its estimate before it has been drawn once).
pub fn dialog_layout(bounds_h: f32, overhead: f32, item_spacing_y: f32, footer_h: f32) -> DialogLayout {
    let max_total_h = bounds_h.max(overhead + footer_h + DIALOG_BODY_MIN_H);
    let max_content_h = max_total_h - overhead;
    let body_max_h = (max_content_h - footer_h - item_spacing_y).max(DIALOG_BODY_MIN_H);
    DialogLayout { max_total_h, max_content_h, body_max_h }
}

/// Where a dialog opens: its middle on the middle of `bounds` (`.pv-scrim`: `align-items: center; justify-content: center`).
pub fn dialog_start_pos(bounds: egui::Rect) -> egui::Pos2 {
    bounds.center()
}

/// What a dialog drew in its last frame (tests read it).
#[derive(Clone, Copy, Debug)]
pub struct DialogReport {
    pub window: egui::Rect,
    /// The fixed buttons row under the title bar (`NOTHING` when the dialog has none).
    pub header: egui::Rect,
    /// The fixed footer (`NOTHING` when the dialog has none).
    pub footer: egui::Rect,
    pub body: egui::Rect,
    pub bounds: egui::Rect,
}

/// The dialogs drawn since the log was last cleared.
#[derive(Clone, Default)]
pub struct DialogLog(pub Vec<(String, DialogReport)>);

/// Forgets the logged dialogs (tests call it before the frame they look at).
pub fn clear_dialog_log(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("dialog_log"), DialogLog::default()));
}

/// The dialogs drawn since `clear_dialog_log`: (title, what they drew).
pub fn dialog_log(ctx: &egui::Context) -> Vec<(String, DialogReport)> {
    ctx.data(|d| d.get_temp::<DialogLog>(egui::Id::unique("dialog_log"))).map(|l| l.0).unwrap_or_default()
}

/// The last frame's report of the dialog with this title.
pub fn dialog_report(ctx: &egui::Context, title: &str) -> Option<DialogReport> {
    ctx.data(|d| d.get_temp::<DialogReport>(egui::Id::unique(("dialog_report", title))))
}

/// A dialog: the title bar (header) and the button footer stay in place, the middle scrolls.
/// Same title style everywhere; it fits in the area the panels leave, less 16 px on every side.
pub struct Dialog<'a> {
    title: String,
    width: f32,
    collapsible: bool,
    resizable: Option<bool>,
    open: Option<&'a mut bool>,
    min_width: f32,
    fill_height: bool,
    /// v6 RS: the line under the title (`text-[11px] pv-text-m`).
    subtitle: Option<String>,
    title_pt: f32,
    /// Small grey text to the right of the title (the prototype's `Table: alco_deposits`).
    beside: Option<String>,
    /// The chip before the title (`Add Column`, `Transform`).
    chip: Option<String>,
    /// The prototype's large window: a fixed share of the screen, so its buttons never jump.
    large: bool,
    /// The height of `show_prototype`'s header, where it is not the prototype's own.
    header_h: f32,
    /// The large window at its greatest size, whatever share of the screen that is.
    roomy: bool,
    /// The large window grown to the whole area (the builders' "Bigger" button).
    full: bool,
}

/// A title without the icon the old windows wrote before it (the prototype's titles have none).
pub fn plain_title(title: &str) -> &str {
    title.trim_start_matches(|c: char| ('\u{E000}'..='\u{F8FF}').contains(&c) || c == ' ')
}

/// The modal window every dialog uses.
pub fn modal<'a>(title: &str) -> Dialog<'a> {
    Dialog { title: title.to_string(), width: DIALOG_DEFAULT_W, collapsible: false, resizable: None, open: None, min_width: 0.0, fill_height: false, subtitle: None, title_pt: DIALOG_TITLE_PT, beside: None, chip: None, large: false, roomy: false, full: false, header_h: PROTO_HEADER_H }
}

/// Tells the dialog log (what the layout tests read) that a prototype dialog was drawn in `window`.
pub fn report_proto_dialog(ctx: &egui::Context, title: &str, window: egui::Rect, bounds: egui::Rect) {
    let report = DialogReport { window, header: egui::Rect::NOTHING, footer: egui::Rect::NOTHING, body: window, bounds };
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::unique(("dialog_report", title)), report);
        let log = d.get_temp_mut_or_default::<DialogLog>(egui::Id::unique("dialog_log"));
        log.0.retain(|(t, _)| t != title);
        log.0.push((title.to_string(), report));
    });
}

impl<'a> Dialog<'a> {
    pub fn collapsible(mut self, v: bool) -> Self {
        self.collapsible = v;
        self
    }
    pub fn default_width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    pub fn resizable(mut self, v: bool) -> Self {
        self.resizable = Some(v);
        self
    }
    /// The dialog opens as tall as the area allows (for a middle made with `body_scroll`, which
    /// always fills the height it is given: egui would otherwise open the window at its default
    /// height, as a resizable window never grows by itself).
    pub fn fill_height(mut self) -> Self {
        self.fill_height = true;
        self
    }
    /// The narrowest the dialog can be made (never more than the area allows).
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = w;
        self
    }
    /// A taller header in `show_prototype`, for a window that has tabs beside its title.
    pub fn header_height(mut self, h: f32) -> Self {
        self.header_h = h;
        self
    }
    /// v6 RS: a line under the title (the prototype's `text-[11px] pv-text-m` subtitle).
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = Some(text.into());
        self
    }
    /// The prototype's small window (`#small-dialog`: `max-w-[540px]`, a 13 px title).
    pub fn small(mut self) -> Self {
        self.width = SMALL_DIALOG_W - 2.0 * SPACE_M - 2.0 * LINE_W;
        self.title_pt = SMALL_DIALOG_TITLE_PT;
        self
    }
    /// Between small and large (owner, 25 Dec 2026): rows with three or four boxes side by side.
    pub fn medium(mut self) -> Self {
        self.width = MEDIUM_DIALOG_W - 2.0 * SPACE_M - 2.0 * LINE_W;
        self
    }
    /// The prototype's large window (`#semi-dialog`: `w-[78vw] max-w-[1180px] h-[76vh] max-h-[820px]`).
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }
    /// A builder's window: the large window at its greatest size (1180 × 820) also where that is more than its share of the
    /// screen, as on a laptop; over the whole screen when `full` (the "Bigger" button).
    pub fn builder(mut self, full: bool) -> Self {
        self.large = true;
        self.roomy = true;
        self.full = full;
        self
    }
    /// Small grey text to the right of the title.
    pub fn beside(mut self, text: impl Into<String>) -> Self {
        self.beside = Some(text.into());
        self
    }
    /// The chip before the title.
    pub fn chip(mut self, text: impl Into<String>) -> Self {
        self.chip = Some(text.into());
        self
    }
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Shows the dialog. `add` calls `body` once for the scrolling middle and `footer` once for
    /// the buttons.
    pub fn show<R>(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut DialogUi<'_>) -> R,
    ) -> Option<egui::InnerResponse<Option<R>>> {
        let bounds = dialog_bounds(dialog_area(ctx));
        // (ctx.fonts holds the context's lock: read the style before, not inside)
        let spacing_y = ctx.global_style().spacing.item_spacing.y;
        // the height of what stays in place around the scrolling middle: the footer and the header
        let footer_id = egui::Id::unique(("dialog_fixed_h", self.title.as_str()));
        let overhead_id = egui::Id::unique(("dialog_overhead", self.title.as_str()));
        let footer_h = ctx.data(|d| d.get_temp::<f32>(footer_id)).unwrap_or(DIALOG_FOOTER_H);
        let overhead = ctx.data(|d| d.get_temp::<f32>(overhead_id)).unwrap_or_else(dialog_overhead_estimate);
        let screen = ctx.content_rect().size();
        let share = if self.roomy { egui::Vec2::splat(1.0) } else { egui::vec2(AC_VW, AC_VH) };
        let height = if self.large && !self.full { (screen.y * share.y).min(AC_MAX_H).min(bounds.height()) } else { bounds.height() };
        let lay = dialog_layout(height, overhead, spacing_y, footer_h);
        // never wider than the area: wide content scrolls sideways inside the dialog
        // (egui's window width is the content's: the frame's two margins come on top)
        let max_inner_w = bounds.width() - 2.0 * SPACE_M;
        let width = if self.full {
            max_inner_w
        } else if self.large {
            (screen.x * share.x).min(AC_MAX_W) - 2.0 * SPACE_M - 2.0 * LINE_W
        } else {
            self.width
        }
        .min(max_inner_w);
        // egui 0.38 sizes a window by its outer edge: the widths given below add the frame's margins and lines
        let frame_w = 2.0 * SPACE_M + 2.0 * LINE_W;
        let title = self.title.clone();
        // A title longer than the dialog is cut with "…": egui makes a window at least as wide as
        // its title, which would push the dialog out of the area.
        let title_w = max_inner_w - 2.0 * DIALOG_TITLE_BUTTON_W;
        let mut job = egui::text::LayoutJob::single_section(
            plain_title(&self.title).to_string(),
            egui::TextFormat { font_id: FontId::new(self.title_pt, family_semibold()), color: Color32::PLACEHOLDER, ..Default::default() },
        );
        job.wrap = egui::text::TextWrapping { max_width: title_w.max(40.0), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
        let galley = ctx.fonts_mut(|f| f.layout_job(job));
        // v6 RS: the prototype's frame (`#semi-dialog`): no egui title bar; a header row with the title on the left, a ghost ✕ on
        // the right when the dialog can be closed, a rule under it; `rounded-xl`, `--shadow-lg`, over the `.pv-scrim` tint
        let dark = ctx.global_style().visuals.dark_mode;
        // (egui keeps a window's size by its id: over the whole screen it is another one, so that it comes back to its usual size)
        let window_id = egui::Id::unique(self.title.as_str());
        let mut window = egui::Window::new(self.title.as_str())
            .id(if self.full { window_id.with("full") } else { window_id })
            .title_bar(false)
            .collapsible(false)
            .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::epaint::MarginF32::ZERO).corner_radius(DIALOG_RADIUS));
        if let Some(r) = self.resizable {
            window = window.resizable(r);
        }
        let mut open_flag = self.open;
        if open_flag.as_deref() == Some(&false) {
            return None;
        }
        if self.fill_height {
            window = window.default_height(lay.max_total_h);
        }
        // every opening starts in the middle, also after the window was dragged away the last time
        let seen_id = egui::Id::unique(("dialog_seen", title.as_str()));
        let pass = ctx.cumulative_pass_nr();
        // (and so does one that is open while the app's own window changes size)
        let opening = ctx.data(|d| d.get_temp::<(u64, egui::Rect)>(seen_id)).is_none_or(|(p, at)| p + 2 < pass || at != bounds);
        ctx.data_mut(|d| d.insert_temp(seen_id, (pass, bounds)));
        if opening {
            window = window.current_pos(dialog_start_pos(bounds));
        }
        dialog_scrim(ctx, &title, dark);
        let can_close = open_flag.is_some();
        let mut close = false;
        let subtitle = self.subtitle.clone();
        let (beside, chip, large) = (self.beside.clone(), self.chip.clone(), self.large);
        let out = window
            .default_width(width + frame_w)
            .min_width(self.min_width.min(max_inner_w) + frame_w)
            .max_width(max_inner_w + frame_w)
            .max_height(lay.max_total_h)
            .constrain_to(bounds)
            // opens in the middle and grows around it; it can still be dragged away
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(dialog_start_pos(bounds))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let (closed, title_row) = dialog_header(ui, galley, HeaderText { subtitle: subtitle.as_deref(), beside: beside.as_deref(), chip: chip.as_deref() }, can_close, &title);
                close = closed;
                ui.spacing_mut().item_spacing = ctx.global_style().spacing.item_spacing;
                egui::Frame::new()
                    .inner_margin(egui::epaint::MarginF32::same(SPACE_M))
                    .show(ui, |ui| {
                        let mut d = DialogUi { ui, body_max_h: lay.body_max_h, footer: None, header: None, body: None, title_row, header_in_title: false, large };
                        let r = add(&mut d);
                        let (footer, header, body) = (d.footer, d.header, d.body);
                        // buttons in the title row take no height of their own
                        let header_h = if d.header_in_title { None } else { header };
                        if footer.is_some() || header.is_some() {
                            let fixed = footer.map_or(0.0, |f| f.height()) + header_h.map_or(0.0, |h| h.height() + spacing_y);
                            ctx.data_mut(|data| data.insert_temp(footer_id, fixed));
                        }
                        (r, footer, header, body, d.header_in_title)
                    })
                    .inner
            });
        if close {
            if let Some(open) = open_flag.as_deref_mut() {
                *open = false;
            }
        }
        out.map(|o| {
            let (r, footer, header, body, in_title) = match o.inner {
                Some((r, f, h, b, t)) => (Some(r), f, h, b, t),
                None => (None, None, None, None, false),
            };
            let window = o.response.rect;
            // what the frame and title bar really add: the window less its content (the middle and
            // the footer; the header is counted with the fixed parts, not here)
            if let Some(b) = body {
                let last = footer.map_or(b.bottom(), |f| f.bottom());
                let first = if in_title { b.top() } else { header.map_or(b.top(), |h| h.top()) };
                let measured = window.height() - (last - first);
                if measured > 0.0 {
                    ctx.data_mut(|d| d.insert_temp(overhead_id, measured));
                }
            }
            let report = DialogReport { window, header: header.unwrap_or(egui::Rect::NOTHING), footer: footer.unwrap_or(egui::Rect::NOTHING), body: body.unwrap_or(egui::Rect::NOTHING), bounds };
            ctx.data_mut(|d| {
                d.insert_temp(egui::Id::unique(("dialog_report", title.as_str())), report);
                let log = d.get_temp_mut_or_default::<DialogLog>(egui::Id::unique("dialog_log"));
                log.0.retain(|(t, _)| t != &title);
                log.0.push((title.clone(), report));
            });
            egui::InnerResponse::new(r, o.response)
        })
    }
}


/// v6 S3: the prototype's dialog frame (`.pv-scrim` centring, a `rounded-xl` box with a header row: a 14 px semibold title on the left
/// and a ghost "✕" on the right, a rule under it). Any v6 dialog can use it; Settings is the first.
pub const PROTO_DIALOG_RADIUS: f32 = 9.375;
/// `px-5 py-3` around the 14 px title at 1.5 line height.
pub const PROTO_HEADER_H: f32 = 39.75;
pub const PROTO_HEADER_PAD_X: f32 = 15.625;
pub const PROTO_TITLE_SIZE: f32 = 14.0;
/// The ✕ button (`pv-btn pv-btn-ghost`).
pub const PROTO_CLOSE: egui::Vec2 = egui::vec2(24.0, 22.0);

impl<'a> Dialog<'a> {
    /// Shows the dialog in the prototype's frame, centred, `size` big (never bigger than the window). `add` draws below the header; the
    /// header's ✕ (or the `open` flag) closes it. `colours` = (text, rule, hover fill).
    pub fn show_prototype<R>(
        self,
        ctx: &egui::Context,
        size: egui::Vec2,
        colours: (Color32, Color32, Color32),
        add: impl FnOnce(&mut egui::Ui, egui::Vec2) -> R,
    ) -> Option<R> {
        let bounds = dialog_bounds(dialog_area(ctx));
        let size = egui::vec2(size.x.min(bounds.width()), size.y.min(bounds.height()));
        let title = self.title.clone();
        let header_h = self.header_h;
        let mut closed = false;
        let frame = egui::Frame::window(&ctx.global_style())
            .inner_margin(egui::epaint::MarginF32::ZERO)
            .corner_radius(PROTO_DIALOG_RADIUS);
        // egui 0.38: a window's size is its outer size, so the content is the size less the frame's line on each side
        let inner = size - egui::Vec2::splat(2.0 * LINE_W);
        let out = egui::Window::new(self.title.as_str())
            .id(egui::Id::unique(("proto_dialog", self.title.as_str())))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(bounds.center())
            .fixed_size(size)
            .frame(frame)
            .show(ctx, |ui| {
                let size = inner;
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                let (rect, _) = ui
                    .allocate_exact_size(egui::vec2(size.x, header_h), egui::Sense::hover());
                ui.painter().text(
                    egui::pos2(rect.left() + PROTO_HEADER_PAD_X, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &title,
                    FontId::new(PROTO_TITLE_SIZE, family_semibold()),
                    colours.0,
                );
                let x = egui::Rect::from_center_size(
                    egui::pos2(
                        rect.right() - PROTO_HEADER_PAD_X - PROTO_CLOSE.x * HALF,
                        rect.center().y,
                    ),
                    PROTO_CLOSE,
                );
                let resp = ui.interact(
                    x,
                    egui::Id::unique(("proto_close", title.as_str())),
                    egui::Sense::click(),
                );
                if resp.hovered() {
                    ui.painter().rect_filled(x, 6.0, colours.2);
                }
                ui.painter().text(
                    x.center(),
                    egui::Align2::CENTER_CENTER,
                    ph::X,
                    FontId::proportional(TEXT_BASE),
                    colours.0,
                );
                closed = resp.clicked();
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    egui::Stroke::new(1.0_f32, colours.1),
                );
                add(ui, egui::vec2(size.x, size.y - header_h))
            });
        let window = out.as_ref().map(|o| o.response.rect);
        if closed {
            if let Some(open) = self.open {
                *open = false;
            }
        }
        if let Some(w) = window {
            let report = DialogReport {
                window: w,
                header: egui::Rect::NOTHING,
                footer: egui::Rect::NOTHING,
                body: w,
                bounds,
            };
            ctx.data_mut(|d| {
                d.insert_temp(
                    egui::Id::unique(("dialog_report", self.title.as_str())),
                    report,
                );
                let log = d.get_temp_mut_or_default::<DialogLog>(egui::Id::unique("dialog_log"));
                log.0.retain(|(t, _)| t != &self.title);
                log.0.push((self.title.clone(), report));
            });
        }
        out.and_then(|o| o.inner)
    }
}

/// v6 T2: the prototype's large tool window (`#semi-dialog`): the scrim, a centred `rounded-xl` box of exactly `size` (never bigger
/// than the window), everything inside drawn by `add`, which gets the inner size. Reported in the dialog log under `title`.
pub fn sheet<R>(ctx: &egui::Context, title: &str, size: egui::Vec2, add: impl FnOnce(&mut egui::Ui, egui::Vec2) -> R) -> Option<R> {
    let bounds = dialog_bounds(dialog_area(ctx));
    let size = egui::vec2(size.x.min(bounds.width()), size.y.min(bounds.height()));
    dialog_scrim(ctx, title, ctx.global_style().visuals.dark_mode);
    let frame = egui::Frame::window(&ctx.global_style()).inner_margin(egui::epaint::MarginF32::ZERO).corner_radius(PROTO_DIALOG_RADIUS);
    let inner = size - egui::Vec2::splat(2.0 * LINE_W);
    let out = egui::Window::new(title)
        .id(egui::Id::unique(("sheet_dialog", title)))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .pivot(egui::Align2::CENTER_CENTER)
        .fixed_pos(bounds.center())
        .fixed_size(size)
        .frame(frame)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            add(ui, inner)
        });
    if let Some(w) = out.as_ref().map(|o| o.response.rect) {
        let report = DialogReport { window: w, header: egui::Rect::NOTHING, footer: egui::Rect::NOTHING, body: w, bounds };
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::unique(("dialog_report", title)), report);
            let log = d.get_temp_mut_or_default::<DialogLog>(egui::Id::unique("dialog_log"));
            log.0.retain(|(t, _)| t != title);
            log.0.push((title.to_string(), report));
        });
    }
    out.and_then(|o| o.inner)
}

/// The prototype's drawer (`#drawer-panel`: `w-[460px] max-w-[92vw] h-full border-l`): a header row with the title and a ghost
/// \u{2715}, then a middle that scrolls (`p-4`). The \u{2715} or a click on the tint beside it closes it. In the dialog log under `title`.
pub fn drawer(ctx: &egui::Context, title: &str, open: &mut bool, add: impl FnOnce(&mut egui::Ui)) {
    let dark = ctx.global_style().visuals.dark_mode;
    let tk = tokens(dark);
    let screen = ctx.content_rect();
    let width = QA_W.min(screen.width() * QA_MAX_VW);
    let panel = egui::Rect::from_min_max(egui::pos2(screen.right() - width, screen.top()), screen.max);
    let tint = egui::Area::new(egui::Id::unique(("drawer_scrim", title))).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
        let (rect, r) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
        ui.painter().rect_filled(rect, 0.0, search_scrim(dark));
        r
    });
    if tint.inner.clicked() {
        *open = false;
    }
    egui::Area::new(egui::Id::unique(("drawer_panel", title))).order(egui::Order::Foreground).fixed_pos(panel.min).constrain(false).show(ctx, |ui| {
        // the panel takes the clicks that fall on it
        ui.allocate_rect(panel, egui::Sense::click());
        ui.painter().rect_filled(panel, 0.0, tk.surface);
        ui.painter().vline(panel.left() + LINE_W * HALF, panel.y_range(), egui::Stroke::new(LINE_W, tk.border));
        let inner = egui::Rect::from_min_max(egui::pos2(panel.left() + LINE_W, panel.top()), panel.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let head = ui.painter().layout_no_wrap(title.to_string(), FontId::new(QA_TITLE, family_semibold()), tk.ink);
            let (closed, _) = dialog_header(ui, head, HeaderText::default(), true, title);
            if closed {
                *open = false;
            }
            egui::ScrollArea::vertical().id_salt(("drawer_body", title)).auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::epaint::MarginF32::same(QA_BODY_PAD)).show(ui, add);
            });
        });
    });
    report_proto_dialog(ctx, title, panel, screen);
}

/// v6 RS: the `.pv-scrim` tint behind a dialog (`--scrim`). It takes no clicks, so the windows behind still work as before.
pub(crate) fn dialog_scrim(ctx: &egui::Context, title: &str, dark: bool) {
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique(("dialog_scrim", title)))
        .order(egui::Order::Middle)
        .interactable(false)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(screen, 0.0, search_scrim(dark));
        });
}

/// What a header row says besides the title.
#[derive(Default, Clone, Copy)]
struct HeaderText<'a> {
    subtitle: Option<&'a str>,
    beside: Option<&'a str>,
    chip: Option<&'a str>,
}

/// v6 RS: a dialog's header row (`px-5 py-3 border-b`): the title (14 px semibold) and its subtitle (11 px muted) on the left, a
/// ghost ✕ on the right when the dialog can be closed. Returns whether the ✕ was pressed, and the free part of the row to the
/// right of the title (where `DialogUi::header_buttons` puts its buttons).
fn dialog_header(ui: &mut egui::Ui, title: std::sync::Arc<egui::Galley>, text: HeaderText<'_>, can_close: bool, id: &str) -> (bool, egui::Rect) {
    let tk = tokens(ui.visuals().dark_mode);
    let subtitle = text.subtitle;
    let w = ui.available_width();
    let h = if subtitle.is_some() { DIALOG_HEADER_SUB_H } else { DIALOG_HEADER_H };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let mut right = rect.right() - DIALOG_HEADER_PAD_X;
    let mut closed = false;
    if can_close {
        let x = egui::Rect::from_center_size(egui::pos2(right - PROTO_CLOSE.x * HALF, rect.center().y), PROTO_CLOSE);
        let resp = ui.interact(x, egui::Id::unique(("dialog_close", id)), egui::Sense::click()).on_hover_text("Close (Esc)");
        if resp.hovered() {
            ui.painter().rect_filled(x, RADIUS_CONTROL, hover_fill(ui.visuals().dark_mode));
        }
        ui.painter().text(x.center(), egui::Align2::CENTER_CENTER, ph::X, FontId::proportional(TEXT_CONTROL), if resp.hovered() { tk.ink } else { tk.ink2 });
        closed = resp.clicked();
        right = x.left() - DIALOG_HEADER_GAP;
    }
    let mut left = rect.left() + DIALOG_HEADER_PAD_X;
    if let Some(chip) = text.chip {
        let g = ui.painter().layout_no_wrap(chip.to_string(), FontId::new(AC_SMALL, family_semibold()), tk.accent);
        let box_size = g.size() + 2.0 * AC_CHIP_PAD;
        let r = egui::Rect::from_min_size(egui::pos2(left, rect.center().y - box_size.y * HALF), box_size);
        ui.painter().rect_filled(r, AC_CHIP_RADIUS, tk.accent_soft);
        ui.painter().galley(r.min + AC_CHIP_PAD, g, tk.accent);
        left = r.right() + AC_HEAD_GAP;
    }
    let sub = subtitle.map(|s| {
        let mut job = egui::text::LayoutJob::single_section(s.to_string(), egui::TextFormat { font_id: FontId::proportional(TEXT_CONTROL_SMALL), color: tk.muted, ..Default::default() });
        job.wrap = egui::text::TextWrapping { max_width: (right - left).max(40.0), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
        ui.fonts_mut(|f| f.layout_job(job))
    });
    let block_h = title.size().y + sub.as_ref().map_or(0.0, |g| g.size().y);
    let top = rect.center().y - block_h * HALF;
    let title_right = left + title.size().x;
    let title_h = title.size().y;
    ui.painter().galley(egui::pos2(left, top), title, tk.ink);
    if let Some(g) = sub {
        ui.painter().galley(egui::pos2(left, top + title_h), g, tk.muted);
    }
    if let Some(b) = text.beside {
        let at = title_right + AC_HEAD_GAP;
        let mut job = egui::text::LayoutJob::single_section(b.to_string(), egui::TextFormat { font_id: FontId::proportional(AC_SMALL), color: tk.muted, ..Default::default() });
        job.wrap = egui::text::TextWrapping { max_width: (right - at).max(40.0), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
        let g = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(egui::pos2(at, rect.center().y - g.size().y * HALF), g, tk.muted);
    }
    ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - LINE_W), rect.max), 0.0, tk.border);
    // the buttons may cover a long subtitle, never the title
    let free_left = (title_right + DIALOG_HEADER_GAP).min(right);
    (closed, egui::Rect::from_min_max(egui::pos2(free_left, rect.top()), egui::pos2(right, rect.bottom() - LINE_W)))
}

/// The inside of a dialog under construction.
pub struct DialogUi<'a> {
    pub ui: &'a mut egui::Ui,
    body_max_h: f32,
    footer: Option<egui::Rect>,
    header: Option<egui::Rect>,
    body: Option<egui::Rect>,
    /// v6 RS: the free part of the header row, right of the title.
    title_row: egui::Rect,
    header_in_title: bool,
    /// The large window: its middle always fills the height it has.
    large: bool,
}

fn halves(ui: &egui::Ui, whole: egui::Rect, left_w: f32, canvas: bool) -> (egui::Rect, egui::Rect) {
    let tk = tokens(ui.visuals().dark_mode);
    let mid = whole.left() + left_w;
    let (l, r) = (egui::Rect::from_min_max(whole.min, egui::pos2(mid, whole.bottom())), egui::Rect::from_min_max(egui::pos2(mid, whole.top()), whole.max));
    if canvas {
        ui.painter().rect_filled(r, 0.0, tk.bg);
    }
    ui.painter().vline(mid, whole.y_range(), egui::Stroke::new(LINE_W, tk.border));
    (l, r)
}

/// A window's middle divided into its settings (`left_w` wide) and the canvas beside them, with the line between.
pub fn two_parts(ui: &egui::Ui, whole: egui::Rect, left_w: f32) -> (egui::Rect, egui::Rect) {
    halves(ui, whole, left_w, true)
}

/// One part of a window's middle: `add` in `rect`, `pad` from its edges, scrolling when it is taller.
pub fn part<R>(ui: &mut egui::Ui, id: &str, rect: egui::Rect, pad: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect.shrink(pad)).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(&mut child, add).inner
}

impl DialogUi<'_> {
    /// v6 RS: buttons in the header row, right-aligned (the prototype puts a dialog's main buttons there, the main one last).
    /// `add` places them right to left: the first one added is the rightmost.
    pub fn header_buttons<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let mut child = self.ui.new_child(egui::UiBuilder::new().max_rect(self.title_row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        child.spacing_mut().item_spacing.x = DIALOG_HEADER_GAP;
        let r = add(&mut child);
        self.header = Some(child.min_rect());
        self.header_in_title = true;
        r
    }

    /// The scrolling middle, between the title bar and the footer: as tall as its content up to
    /// what the area leaves, with the vertical bar always shown. Content wider than the dialog
    /// scrolls sideways inside it; it never makes the dialog wider.
    pub fn body<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let top = self.ui.cursor().top();
        // egui 0.38 lays a window's content out in last frame's size: the middle is offered its
        // full height here, so the dialog reaches its size on the next frame instead of growing
        // by the footer's height each frame
        let max_rect = egui::Rect::from_min_size(self.ui.cursor().min, egui::vec2(self.ui.available_width(), self.body_max_h));
        let out = self.ui.scope_builder(egui::UiBuilder::new().max_rect(max_rect), |ui| {
            egui::ScrollArea::vertical()
                .max_height(self.body_max_h)
                .auto_shrink([false, !self.large])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("dialog_body_x")
                        .auto_shrink([false, true])
                        .show(ui, add)
                        .inner
                })
                .inner
        });
        self.body = Some(self.used_since(top));
        out.inner
    }

    /// The middle of the window from edge to edge, down to the footer's rule: the place `two_parts` divides.
    pub fn whole_middle(&mut self) -> egui::Rect {
        let at = self.ui.cursor().min;
        let inner = egui::Rect::from_min_size(at, egui::vec2(self.ui.available_width(), self.body_max_h));
        self.ui.allocate_rect(inner, egui::Sense::hover());
        self.body = Some(inner);
        // over the margin of the dialog's content
        egui::Rect::from_min_max(inner.min - egui::Vec2::splat(SPACE_M), egui::pos2(inner.right() + SPACE_M, inner.bottom() + self.ui.spacing().item_spacing.y))
    }

    /// The middle of a large window in two parts, from edge to edge, with a line between: `left` is `left_w` wide (half when
    /// `None`), `right` stands on the canvas colour when `canvas` (the preview side). Each part scrolls on its own.
    pub fn split(&mut self, left_w: Option<f32>, canvas: bool, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
        let whole = self.whole_middle();
        let (l, r) = halves(self.ui, whole, left_w.unwrap_or(whole.width() * 0.5), canvas);
        part(self.ui, "dialog_left", l, if left_w.is_some() { NAV_PAD } else { AC_PAD }, left);
        part(self.ui, "dialog_right", r, AC_PAD, right);
    }

    /// The rectangle the content added since `top`.
    fn used_since(&self, top: f32) -> egui::Rect {
        let m = self.ui.min_rect();
        egui::Rect::from_min_max(egui::pos2(m.left(), top), egui::pos2(m.right(), m.bottom()))
    }

    /// The height the scrolling middle may have.
    pub fn body_max_h(&self) -> f32 {
        self.body_max_h
    }

    /// A middle that is always as tall as the dialog may be and scrolls as a whole (vertical bar
    /// always shown) when its content is taller; the content may use `body_max_h()` to fill what
    /// is left (the schema dialog's lists scroll on their own inside it).
    pub fn body_scroll<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let top = self.ui.cursor().top();
        // offered its full height, as in `body`
        let max_rect = egui::Rect::from_min_size(self.ui.cursor().min, egui::vec2(self.ui.available_width(), self.body_max_h));
        let out = self.ui.scope_builder(egui::UiBuilder::new().max_rect(max_rect), |ui| {
            egui::ScrollArea::vertical()
                .max_height(self.body_max_h)
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, add)
                .inner
        });
        self.body = Some(self.used_since(top));
        out.inner
    }

    /// The fixed footer (`border-t flex justify-end gap-2`): a rule from edge to edge, then the buttons at the right end.
    /// `add` gives the main button first: it stands last, at the right, with Cancel to its left. Buttons that do not fit wrap
    /// to a second line; the middle then gets less height.
    pub fn footer<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let top = self.ui.cursor().top();
        let (gap, _) = self.ui.allocate_exact_size(egui::vec2(self.ui.available_width(), DIALOG_FOOTER_GAP), egui::Sense::hover());
        let border = tokens(self.ui.visuals().dark_mode).border;
        self.ui.painter().hline(gap.x_range().expand(SPACE_M), gap.top(), egui::Stroke::new(LINE_W, border));
        // a layout whose rows run from the right: `horizontal_wrapped` inside it puts what is added first at the right end
        let r = self.ui.with_layout(egui::Layout::top_down(egui::Align::Max), add).inner;
        let bottom = self.ui.min_rect().bottom();
        self.footer = Some(egui::Rect::from_min_max(
            egui::pos2(self.ui.min_rect().left(), top),
            egui::pos2(self.ui.min_rect().right(), bottom),
        ));
        r
    }

    /// The footer with a line at its far left (what the main button does to the file), cut when the buttons leave no room for it.
    pub fn footer_note<R>(&mut self, note: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        self.footer_left(
            |ui| {
                let muted = tokens(ui.visuals().dark_mode).muted;
                ui.add(egui::Label::new(egui::RichText::new(note).size(AC_TABLE_TEXT).color(muted)).truncate());
            },
            add,
        )
    }

    /// The footer with something at its far left: a line, or a button that removes things (it stands apart from the others).
    pub fn footer_left<R>(&mut self, left: impl FnOnce(&mut egui::Ui), add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let mut used = egui::Rect::NOTHING;
        let r = self.footer(|ui| {
            let out = ui.horizontal_wrapped(add);
            used = out.response.rect;
            out.inner
        });
        let from = self.ui.min_rect().left();
        let room = egui::Rect::from_min_max(egui::pos2(from, used.top()), egui::pos2(used.left() - AC_HEAD_GAP, used.bottom()));
        if used.is_positive() && room.width() > DIALOG_NOTE_MIN_W {
            let mut child = self.ui.new_child(egui::UiBuilder::new().id_salt("dialog_footer_left").max_rect(room).layout(egui::Layout::left_to_right(egui::Align::Center)));
            left(&mut child);
        }
        r
    }

    /// Content between the title bar and the scrolling middle that must stay in view (a row of
    /// buttons, a banner). Call it before `body`; it takes height from the middle.
    pub fn header<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let top = self.ui.cursor().top();
        let r = add(self.ui);
        let m = self.ui.min_rect();
        self.header = Some(egui::Rect::from_min_max(egui::pos2(m.left(), top), egui::pos2(m.right(), m.bottom())));
        r
    }
}
