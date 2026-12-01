# DS4 Component Kit Specification (`src/ui/kit/`)

All shared UI controls live in `src/ui/kit/` and consume tokens exclusively from `src/design/` (`active_palette`, `radius`, `spacing`, `stroke`, `type_scale`). Every interactive widget draws a 2 px brand focus ring (`pal.lines.focus_ring`) on keyboard focus and explains why on hover whenever disabled.

| ID | Module | Components | Supported States & Guarantees |
| --- | --- | --- | --- |
| DS4.1 | `src/ui/kit/buttons.rs` | `button`, `icon_button`, `segmented_control`, `checkbox`, `radio`, `toggle_switch` | `Primary` / `Secondary` / `Ghost` / `Danger`; hover, pressed, selected, 2 px focus ring, loading (`…`), disabled with hover explanation (`disabled_reason`) |
| DS4.2 | `src/ui/kit/fields.rs` | `text_field`, `number_field`, `search_field`, `date_field`, `combo_field` | Label, placeholder, unit suffix (`Cr`, `%`, `bps`), inline error border & caption, clear button on search, 2 px focus ring, disabled explanation |
| DS4.3 | `src/ui/kit/chips.rs` | `chip`, `filter_pill`, `status_badge`, `delta_pill` | Selectable chip, removable `Field: Value ×` filter pill, status badges (`Neutral`/`Brand`/`Good`/`Warn`/`Bad`/`Info`) pairing soft fill + icon prefix, delta pill (arrow + words, never colour alone) |
| DS4.4 | `src/ui/kit/nav.rs` | `tab_item`, `rail_item`, `breadcrumb`, `toolbar_row` | Active 2 px brand indicator on tabs & rail, closable tabs, clickable breadcrumb ancestry, single-row toolbar with bottom hairline |
| DS4.5 | `src/ui/kit/overlays.rs` | `popover_frame`, `menu_row`, `rich_tooltip_body` | Elevation-2 raised surface with shadow, keyboard shortcut hint alignment, selected & disabled-with-reason menu/palette rows |
| DS4.6 | `src/ui/kit/dialogs.rs` | `show_dialog`, `notice_banner`, `empty_state`, `progress_bar`, `skeleton` | Clamped modal widths `Small` (420) / `Medium` (640) / `Large` (960) fitting `800×560` and `1320×740`, translucent scrim, `Esc` closes, `Ctrl+Enter` confirms, notices with status badge + text, brand progress bar, `reduce_motion`-aware skeleton |
| DS4.7 | `src/ui/kit/gallery.rs` | `show_gallery` (`Help > Design kit`) | Live interactive showcase of all 6 component groups in light and dark themes |
