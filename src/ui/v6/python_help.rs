//! v6 P6: Python help (button "Python help" in the Python editor), a panel at the right so the script stays in view. What `pivotry` gives a script, three snippets to start from,
//! and how to add a library with no internet (it opens the Python packages dialog). The prototype has no such
//! panel: it is the prototype's own drawer.

use crate::ui::prelude::*;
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

impl MicroParquetApp {
    pub(crate) fn render_python_help(&mut self, ctx: &egui::Context) {
        if !self.shell6.python_help {
            return;
        }
        let (mut open, mut packages) = (true, false);
        theme::drawer(ctx, words::TITLE, &mut open, |ui| {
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
            packages = ui.button(words::PACKAGES).clicked();
        });
        if packages {
            self.open_python_packages();
        }
        self.shell6.python_help = open;
    }
}
