# Third-party notices

Both **Pivotry** and **MicroParquet** bundle the following third-party assets and libraries. The font licence texts are in `assets/fonts/`, one file per family; each font is also compiled into the program.

| Component | Used for | Licence | Where |
|---|---|---|---|
| JetBrains Mono (Regular, SemiBold, Bold) | Numbers, dates and number-like codes in cells, totals, counts | SIL Open Font License 1.1 | Compiled into the program (`include_bytes!`) from `assets/fonts/JetBrainsMono-*.ttf`; licence text `assets/fonts/OFL-JetBrainsMono.txt` |
| Noto Emoji pictures (19 emojis, 64 px PNG) | The prototype's emojis (home pills, Save, Burst PDF, Frozen, Tidy, key, chart types, bookmark) | Apache License 2.0 | Compiled into the program (`include_bytes!`) from `assets/emoji/*.png`, drawn from the Noto Emoji SVGs of Google (googlefonts/noto-emoji, via the iconify-json/noto package). No picture is read from disk or the network at run time. |
| Source Sans 3 (Regular, Medium, SemiBold, Bold) | UI text and table headings | SIL Open Font License 1.1 | Compiled into the program (`include_bytes!`) from `assets/fonts/SourceSans3-*.ttf`; licence text `assets/fonts/OFL-SourceSans3.md` (the one copy; Copyright 2010-2024 Adobe, Reserved Font Name "Source"). No font file is read from disk at run time. |
| Carlito (Regular, Bold) | A font choice for report text (same widths as Calibri) | SIL Open Font License 1.1 | Compiled into the program (`include_bytes!`) from `assets/fonts/Carlito-*.ttf`; licence text `assets/fonts/OFL-Carlito.txt`. The files are unchanged. |
| Caladea (Regular, Bold) | A font choice for report text (same widths as Cambria) | SIL Open Font License 1.1 | Compiled into the program (`include_bytes!`) from `assets/fonts/Caladea-*.ttf`; licence text `assets/fonts/OFL-Caladea.txt`. The files are unchanged. |
| Liberation Sans, Liberation Serif (Regular, Bold) | Font choices for report text (same widths as Arial and Times New Roman) | SIL Open Font License 1.1 | Compiled into the program (`include_bytes!`) from `assets/fonts/LiberationSans-*.ttf`, `assets/fonts/LiberationSerif-*.ttf`; licence text `assets/fonts/OFL-Liberation.txt`. The files are unchanged. |
| Phosphor Icons (Regular) via the `egui-phosphor` crate 0.7 | Toolbar, button and status icons | MIT (icons) / MIT or Apache-2.0 (crate) | Compiled into the program |
| egui, eframe, egui_extras, egui_plot 0.29 | User interface | MIT or Apache-2.0 | Compiled into the program |
| Polars 0.43 | Data engine | MIT | Compiled into the program; one line of `polars-io` corrected, see `vendor/README.md` |
| Apache ECharts 6.1.0 (`echarts.min.js`, from the npm package `echarts@6.1.0`; SHA-256 `b66b25aeb4df84e33199dc21694014d336d222cbd9deb0e5a7c14bd6aa0d0fd0`) | Charts in the HTML export and chart books (Phase 7) | Apache-2.0 (the d3 parts it contains: BSD-3-Clause, `LICENSE-d3`) | Compiled into the program (`include_str!`) from `assets/vendor/echarts/echarts.min.js` and written into each exported HTML file; `LICENSE`, `NOTICE` and `LICENSE-d3` are beside it. HTML files never load it, or anything else, from a URL. |
| Bangladesh district and division outlines | Choropleth and flow maps | Creative Commons Attribution 3.0 IGO (CC BY 3.0 IGO) | `assets/map_packs/bangladesh_districts.geojson` and `bangladesh_divisions.geojson`, copied beside the app. Source: Bangladesh Bureau of Statistics and OCHA, through geoBoundaries (gbOpen BGD ADM2). Changed: outlines simplified, names in the 2018 spelling, districts joined into divisions. |
| World country outlines | Choropleth and flow maps | Public domain | `assets/map_packs/world_countries.geojson`, copied beside the app. Made with Natural Earth (1:50m countries). Changed: outlines simplified, other common names added. |
| `printpdf` 0.7, `rust_xlsxwriter` 0.79, `zip` 2.6.1 | Vector PDF export, Excel `.xlsx` export, and pure-Rust `.xlsx`/`.pptx` ZIP handling | MIT / Apache-2.0 | Compiled into the program |

Other Rust crates are listed in `Cargo.lock`; each is licensed under its own terms.
