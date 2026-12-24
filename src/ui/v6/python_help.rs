//! v6 P6: Python help (button "Python help" in the Python editor). What `pivotry` gives a script, three snippets to start from,
//! and how to add a library with no internet (it opens the Python packages dialog). The prototype has no such dialog, so it is
//! built from the About dialog's sizes.

use crate::ui::prelude::*;

pub mod words {
    pub const TITLE: &str = "Python help";
    pub const HELPERS_HEAD: &str = "What a script can use";
    pub const HELPERS: &[(&str, &str)] = &[
        ("df", "The open table, a Polars DataFrame. Change it, or hand back another with pivotry.output(...)."),
        ("pivotry.table()", "The open table again (same as df)."),
        ("pivotry.table(\"tab name\")", "A table linked in the Model, read by its tab name. The step remembers which tables it read."),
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
    pub const CLOSE: &str = "Close";
}

impl MicroParquetApp {
    pub(crate) fn render_python_help(&mut self, ctx: &egui::Context) {
        if !self.shell6.python_help {
            return;
        }
        let tk = *theme::tokens(self.dark_mode);
        let (mut open, mut close, mut packages) = (true, false, false);
        theme::modal(words::TITLE).open(&mut open).default_width(theme::DIALOG_W_ABOUT).show(ctx, |d| {
            d.body_scroll(|ui| {
                ui.set_max_width(ui.available_width());
                ui.label(egui::RichText::new(words::HELPERS_HEAD).strong());
                for (name, what) in words::HELPERS {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::mono(*name));
                        ui.label(egui::RichText::new(*what).color(tk.muted));
                    });
                }
                ui.add_space(theme::SPACE_S);
                ui.label(egui::RichText::new(words::SNIPPETS_HEAD).strong());
                for (name, code) in words::SNIPPETS {
                    ui.label(egui::RichText::new(*name).color(tk.muted));
                    ui.label(theme::mono(*code));
                }
                ui.add_space(theme::SPACE_S);
                ui.label(egui::RichText::new(words::LIBS_HEAD).strong());
                for line in words::LIBS {
                    ui.add(egui::Label::new(*line).wrap());
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    packages = ui.button(words::PACKAGES).clicked();
                    close = ui.button(words::CLOSE).clicked();
                });
            });
        });
        if packages {
            self.open_python_packages();
        }
        self.shell6.python_help = open && !close;
    }
}
