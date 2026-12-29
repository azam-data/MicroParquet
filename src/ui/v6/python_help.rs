//! v6 P6: Python help (button "Python help" in the Python editor), a panel at the right so the script stays in view. What `pivotry` gives a script, three snippets to start from,
//! and how to add a library with no internet (it opens the Python packages dialog). The prototype has no such panel.

use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{galley, Mc};
use crate::ui::window_kit as kit;

pub mod words {
    pub const TITLE: &str = "Python help";
    pub const CELLS_HEAD: &str = "Working in cells";
    pub const CELLS: &[&str] = &[
        "Shift+Enter runs a cell and goes to the next. Ctrl+Enter runs it and stays. Alt+Enter runs it and adds a cell under it.",
        "A cell shows what it prints, and its last line when that is a table, a chart or a value. End the line with ; to hide it.",
        "Python stays open, so a cell can use what the cells before it made. Restart Python forgets it all and reads the table again.",
        "Send to (under a table) opens it as a new tab, with a pivot or a chart if you like; Save as Chart (under a picture) keeps it on the Visuals page. The app runs the cells from the top down to that result in a fresh Python, so what you keep does not depend on the order you ran them in.",
        "Copy code to Script puts the code cells, without the text, into a new script. Save a script as a step or a chart with the buttons at the top.",
        "In a .py file, a line with # %% starts a new cell.",
    ];
    pub const HELPERS_HEAD: &str = "What a script can use";
    pub const HELPERS: &[(&str, &str)] = &[
        ("df", "The open table, a Polars DataFrame. Change it, or hand back another with pivotry.output(...)."),
        ("pivotry.table()", "The open table again (same as df)."),
        ("loans", "Another table by its nickname, a DataFrame like df. Give nicknames under Tables and columns, on the Data page (right-click a table) or while importing."),
        ("pivotry.table(\"tab name\")", "A table linked in the Model, read by its tab name. A step remembers which tables it read."),
        ("pivotry.output(df)", "Hands the result back. If the script does not call it, df as it ends is the result."),
        ("pivotry.show(fig)", "Python charts only: hands back a matplotlib or seaborn figure as a picture. pivotry.show(fig, data=table) says which numbers sit behind it."),
        ("pl", "Polars, already imported. pandas works too: df.to_pandas() and pl.from_pandas(...)."),
    ];
    pub const SNIPPETS_HEAD: &str = "Snippets to start from";
    pub const SNIPPETS: &[(&str, &str)] = &[
        ("New column", "df = df.with_columns((pl.col(\"Balance\") * 100).alias(\"Balance x100\"))"),
        ("Total by group", "df = df.group_by(\"Branch\").agg(pl.col(\"Balance\").sum().alias(\"Total\"))"),
        ("Draw a chart", "import matplotlib.pyplot as plt\nfig, ax = plt.subplots()\nax.bar(df[\"Branch\"].to_list(), df[\"Total\"].to_list())\npivotry.show(fig)"),
    ];
    pub const LIBS_HEAD: &str = "Adding a library with no internet";
    pub const LIBS: &[&str] = &[
        "1. On a PC with internet, run: pip download <library> --python-version 3.12 --platform win_amd64 --only-binary=:all: -d wheels",
        "2. Copy the wheels folder to this PC (every .whl in it, because a library needs the libraries it uses).",
        "3. Open Python packages, press Add from folder and pick that folder. If a wheel is missing, the message names it and who needs it.",
    ];
    pub const PACKAGES: &str = "Python packages\u{2026}";
    pub const COPY: &str = "Copy";
}

/// The panel at the right of the editor; `true` when Python packages was pressed.
pub(super) fn panel(ui: &mut egui::Ui, rect: egui::Rect, m: &Mc) -> bool {
    let c = &m.c;
    ui.painter().rect_filled(rect, 0.0, c.surface);
    ui.painter().vline(rect.left() + 0.5, rect.y_range(), egui::Stroke::new(1.0_f32, c.border));
    let g = galley(ui, words::TITLE, t::SLOG_PANE_HEAD_TEXT, theme::family_semibold(), c.text, None);
    let head = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), g.size().y + 2.0 * t::SLOG_RES_HEAD_PAD.y));
    ui.painter().hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
    ui.painter().galley(egui::pos2(head.left() + t::SLOG_RES_HEAD_PAD.x, head.center().y - g.size().y * 0.5), g, c.text);
    let body = egui::Rect::from_min_max(egui::pos2(rect.left() + 1.0, head.bottom()), rect.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(body.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt("python_help").auto_shrink([false, false]).show(&mut child, |ui| egui::Frame::new().inner_margin(egui::epaint::MarginF32::same(t::SLOG_RES_HEAD_PAD.x)).show(ui, text).inner).inner
}

fn text(ui: &mut egui::Ui) -> bool {
    kit::label(ui, words::CELLS_HEAD);
    for line in words::CELLS {
        ui.add(egui::Label::new(*line).wrap());
        ui.add_space(theme::SPACE_S);
    }
    kit::gap(ui);
    kit::label(ui, words::HELPERS_HEAD);
    for (name, what) in words::HELPERS {
        ui.label(theme::mono(*name));
        kit::note(ui, *what);
        ui.add_space(theme::SPACE_S);
    }
    kit::gap(ui);
    kit::label(ui, words::SNIPPETS_HEAD);
    for (name, code) in words::SNIPPETS {
        ui.horizontal(|ui| {
            ui.label(*name);
            if kit::small_button(ui, words::COPY, true, "").clicked() {
                ui.ctx().copy_text(code.to_string());
            }
        });
        ui.add(egui::Label::new(theme::mono(*code)).wrap());
        ui.add_space(theme::SPACE_S);
    }
    kit::gap(ui);
    kit::label(ui, words::LIBS_HEAD);
    for line in words::LIBS {
        ui.add(egui::Label::new(*line).wrap());
        ui.add_space(theme::SPACE_S);
    }
    ui.button(words::PACKAGES).clicked()
}
