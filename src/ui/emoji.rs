//! v6 G5: full-colour emojis. egui draws text from outline fonts only, so a colour emoji font cannot be drawn directly. The
//! prototype's emojis are small pictures (64 px, Noto Emoji, Apache 2.0, see THIRD_PARTY_NOTICES.md) compiled into the app and
//! drawn at the text size. Only the emojis the prototype uses are here; anything else is not an emoji of this app.

use eframe::egui;
use std::collections::HashMap;

/// The calendar, bookmark, sparkles, snowflake and warning emojis are in the set for screens that show them in text the prototype
/// draws with an emoji (labels written with `\u{..}` start with the character; `lead` finds it).
macro_rules! emojis {
    ($(($name:ident, $ch:expr, $file:expr)),* $(,)?) => {
        $(#[allow(dead_code)] pub const $name: char = $ch;)*
        /// Every emoji of the app: the character and its picture.
        pub const ALL: &[(char, &[u8])] = &[$(($ch, include_bytes!(concat!("../../assets/emoji/", $file, ".png")))),*];
    };
}

emojis! {
    (GLOBE, '\u{1F310}', "1f310"),
    (DONUT, '\u{1F369}', "1f369"),
    (SAVE, '\u{1F4BE}', "1f4be"),
    (PAGE, '\u{1F4C4}', "1f4c4"),
    (CALENDAR, '\u{1F4C5}', "1f4c5"),
    (LINE_CHART, '\u{1F4C8}', "1f4c8"),
    (BAR_CHART, '\u{1F4CA}', "1f4ca"),
    (CLIPBOARD, '\u{1F4CB}', "1f4cb"),
    (TABS, '\u{1F4D1}', "1f4d1"),
    (KEY, '\u{1F511}', "1f511"),
    (BOOKMARK, '\u{1F516}', "1f516"),
    (PRINTER, '\u{1F5A8}', "1f5a8"),
    (DIVIDERS, '\u{1F5C2}', "1f5c2"),
    (LADDER, '\u{1FA9C}', "1fa9c"),
    (SPARKLES, '\u{2728}', "2728"),
    (BOLT, '\u{26A1}', "26a1"),
    (SNOWFLAKE, '\u{2744}', "2744"),
    (WARNING, '\u{26A0}', "26a0"),
    (CLOCK, '\u{1F550}', "1f550"),
}

/// True for a character that is one of the app's emojis.
pub fn is_emoji(ch: char) -> bool {
    ALL.iter().any(|(c, _)| *c == ch)
}

/// The emoji a text starts with and the rest of it without the space after it ("🌐 HTML table" gives GLOBE and "HTML table").
pub fn lead(s: &str) -> Option<(char, &str)> {
    let ch = s.chars().next().filter(|c| is_emoji(*c))?;
    Some((ch, s[ch.len_utf8()..].trim_start()))
}

/// The picture of an emoji as a texture (made once per window, then reused).
pub fn texture(ctx: &egui::Context, ch: char) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("g5_emoji_textures");
    let mut map: HashMap<char, egui::TextureHandle> = ctx.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    if let Some(t) = map.get(&ch) {
        return Some(t.clone());
    }
    let bytes = ALL.iter().find(|(c, _)| *c == ch)?.1;
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let colour = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let tex = ctx.load_texture(format!("emoji-{:x}", ch as u32), colour, egui::TextureOptions::LINEAR);
    map.insert(ch, tex.clone());
    ctx.data_mut(|d| d.insert_temp(id, map));
    Some(tex)
}

/// Width an emoji takes at a text size (the picture is square and as tall as the text is wide).
pub fn width(size: f32) -> f32 {
    (size * crate::ui::theme::EMOJI_SCALE).round()
}

/// The emoji as an egui image of the given side, for widgets that take one (a button with an image and text).
pub fn image(ctx: &egui::Context, ch: char, side: f32) -> Option<egui::Image<'static>> {
    let tex = texture(ctx, ch)?;
    Some(egui::Image::new(egui::load::SizedTexture::new(tex.id(), egui::vec2(side, side))))
}

/// Draws an emoji centred in `rect`, as big as the shorter side.
pub fn paint(ui: &egui::Ui, ch: char, rect: egui::Rect) {
    if let Some(tex) = texture(ui.ctx(), ch) {
        let side = rect.width().min(rect.height());
        let r = egui::Rect::from_center_size(rect.center(), egui::vec2(side, side));
        ui.painter().image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emoji_picture_is_a_square_png() {
        for (ch, bytes) in ALL {
            let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).unwrap_or_else(|e| panic!("{ch:?}: {e}"));
            assert_eq!(img.width(), img.height(), "{ch:?}");
            assert!(img.width() >= 32, "{ch:?}");
        }
    }

    #[test]
    fn lead_splits_the_emoji_from_the_words() {
        assert_eq!(lead("\u{1F310} HTML table"), Some((GLOBE, "HTML table")));
        assert_eq!(lead("HTML table"), None);
    }
}
