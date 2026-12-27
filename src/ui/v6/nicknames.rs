//! A table's nickname: the one word SQL and Python call it by (`linked_tables`). It is given while a table is brought in
//! (Columns and types, the Excel sheet picker, Paste), from the table's menu on the Data page, or in the SQL and Python
//! editors under "Tables and columns".

use crate::ui::prelude::*;
use crate::ui::v6::small_window::esc_closes;
use crate::ui::window_kit as kit;
use micro_parquet::linked_tables::{check_nickname, suggest_nickname};

pub mod words {
    pub const LABEL: &str = "Nickname";
    pub const MENU: &str = "Nickname\u{2026}";
    pub const TITLE: &str = "Nickname for SQL and Python";
    pub const TIP: &str = "One word you can call this table by in the SQL and Python editors. Leave it empty if you don't need one.";
    pub const SAVE: &str = "Save nickname";
    pub const REMOVE: &str = "Remove nickname";
    pub const GIVE: &str = "Give a nickname";
    pub const GIVE_TIP: &str = "This table has no nickname yet. Give it one to read it here.";
    pub fn lead(table: &str) -> String {
        format!("What should SQL and Python call \"{table}\"?")
    }
    pub fn example(nick: &str) -> String {
        format!("SQL: SELECT * FROM {nick}\nPython: {nick}.head()")
    }
    pub fn given(table: &str, nick: &str) -> String {
        format!("\"{table}\" can now be called {nick} in SQL and Python.")
    }
    pub fn removed(table: &str) -> String {
        format!("\"{table}\" has no nickname any more.")
    }
    pub fn hint(nick: &str) -> String {
        format!("for example {nick}")
    }
}

/// A nickname being typed, and why it can't be used.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NickDraft {
    pub text: String,
    pub problem: Option<String>,
}

impl NickDraft {
    pub(crate) fn nick(&self) -> Option<String> {
        Some(self.text.trim().to_string()).filter(|t| !t.is_empty())
    }

    /// Checks what is typed against the other tables' names; empty is fine (no nickname).
    pub(crate) fn check(&mut self, others: &[(String, Option<String>)]) {
        self.problem = self.nick().and_then(|n| check_nickname(&n, others).err());
    }
}

/// The window opened from a table's menu.
#[derive(Clone, Debug)]
pub struct NickWindow {
    pub tab: u64,
    pub draft: NickDraft,
}

impl MicroParquetApp {
    /// The names of every table but `tab`: a nickname must be none of them.
    pub(crate) fn nickname_others(&self, tab: Option<u64>) -> Vec<(String, Option<String>)> {
        self.tabs.iter().filter(|t| Some(t.id) != tab && !self.chart_tabs.contains_key(&t.id)).map(|t| (t.title.clone(), self.project.nicknames.get(&t.id).cloned())).collect()
    }

    /// Gives table `tab` its nickname, or takes it away. The table may still be loading (`title` names it).
    pub(crate) fn set_nickname(&mut self, tab: u64, title: &str, nick: Option<String>) -> Result<(), String> {
        if self.project.nicknames.get(&tab) == nick.as_ref() {
            return Ok(());
        }
        if let Some(n) = &nick {
            check_nickname(n, &self.nickname_others(Some(tab)))?;
        }
        let line = nick.as_ref().map_or_else(|| words::removed(title), |n| words::given(title, n));
        match nick {
            Some(n) => self.project.nicknames.insert(tab, n),
            None => self.project.nicknames.remove(&tab),
        };
        self.apply(crate::ui::change::Change::no_undo(micro_parquet::shell6::Panel6::Data, line.clone()));
        self.status_message = line;
        Ok(())
    }

    /// The nickname typed while the table was brought in; gives what to add to the message.
    pub(crate) fn nickname_at_import(&mut self, tab: u64, title: &str, nick: Option<String>) -> String {
        let Some(n) = nick else { return String::new() };
        match self.set_nickname(tab, title, Some(n.clone())) {
            Ok(()) => format!(" {}", words::given(title, &n)),
            Err(why) => format!(" It has no nickname: {why}"),
        }
    }

    pub(crate) fn open_nickname(&mut self, tab: u64) {
        let Some(title) = self.tabs.iter().find(|t| t.id == tab).map(|t| t.title.clone()) else { return };
        let mut text = self.project.nicknames.get(&tab).cloned().unwrap_or_else(|| suggest_nickname(&title));
        let others = self.nickname_others(Some(tab));
        if !self.project.nicknames.contains_key(&tab) && check_nickname(&text, &others).is_err() {
            text = String::new();
        }
        self.shell6.nickname = Some(NickWindow { tab, draft: NickDraft { text, problem: None } });
    }

    pub(crate) fn render_nickname(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.shell6.nickname.take() else { return };
        let Some(title) = self.tabs.iter().find(|t| t.id == win.tab).map(|t| t.title.clone()) else { return };
        win.draft.check(&self.nickname_others(Some(win.tab)));
        let had = self.project.nicknames.contains_key(&win.tab);
        let problem = win.draft.problem.clone().or_else(|| win.draft.nick().is_none().then(|| words::TIP.to_string()));
        let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter)) && problem.is_none();
        let (mut open, mut save, mut remove, mut cancel) = (true, enter, false, esc_closes(ctx));
        theme::modal(words::TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.add(egui::Label::new(words::lead(&title)).wrap());
                kit::gap(ui);
                kit::mono_box(ui, words::LABEL, &mut win.draft.text);
                kit::gap(ui);
                match (&win.draft.problem, win.draft.nick()) {
                    (Some(why), _) => theme::error_label(ui, why),
                    (None, Some(n)) => kit::note(ui, words::example(&n)),
                    (None, None) => kit::note(ui, words::TIP),
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    save |= kit::main_button(ui, words::SAVE, problem.as_deref());
                    if had {
                        remove = ui.button(words::REMOVE).clicked();
                    }
                    cancel |= ui.button(kit::words::CANCEL).clicked();
                });
            });
        });
        if save || remove {
            let nick = win.draft.nick().filter(|_| !remove);
            if let Err(why) = self.set_nickname(win.tab, &title, nick) {
                win.draft.problem = Some(why);
                self.shell6.nickname = Some(win);
            }
        } else if open && !cancel {
            self.shell6.nickname = Some(win);
        }
    }
}

/// The nickname box of an import window, on one line: its label, the box, and what is wrong with it.
pub(crate) fn nickname_row(ui: &mut egui::Ui, draft: &mut NickDraft, title: &str, others: &[(String, Option<String>)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(theme::CHECK_GAP, theme::SCHEMA_OPTION_GAP_Y);
        theme::row_label(ui, egui::RichText::new(words::LABEL));
        let edit = egui::TextEdit::singleline(&mut draft.text).id_salt("nickname").font(egui::TextStyle::Monospace).desired_width(theme::NICKNAME_W).hint_text(words::hint(&suggest_nickname(title)));
        ui.add(edit).on_hover_text(words::TIP);
        draft.check(others);
        if let Some(why) = &draft.problem {
            theme::error_label(ui, why);
        }
    });
}
