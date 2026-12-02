# DS0.5 Export Preview Capabilities in Cloud Container

Empirically verified on the Ubuntu 24.04 cloud container (`feat/pivotry-shared-core`, 1 Dec 2026).

| Format | Visual PNG in Cloud Container? | Tooling Available | Automated Checks in Container | Owner Manual Check (DS7) |
| --- | --- | --- | --- | --- |
| **App UI (egui)** | **Yes** | Headless `egui` + `tools/egui_mesh_png.py` (`/usr/bin/python3` with `numpy` 1.26.4, `Pillow` 10.2.0) + `tools/contact_sheet.py` | 16 canonical screens × 2 themes × 2 editions + 4×4 contact sheets | Dark theme shots & office laptop (1536×864) feel |
| **PDF** | **Yes** | `pdftoppm` 24.02.0 & `pdftotext` (`poppler-utils`) | Render pages to PNG for contact sheet; verify embedded text, layout, and token hex colours | Print preview on A4 |
| **HTML** | **Yes** | `google-chrome --headless=new` (verified 4.8 KB PNG probe) & `playwright` | Render offline HTML + bundled ECharts to PNG; verify CSS variables, ARIA, and `< 5 MB` email check | Interactive hover/filter in browser |
| **PowerPoint (`.pptx`)** | **No** (`libreoffice` not installed) | Python `zipfile` / XML golden tests | Verify `theme1.xml` palette hexes, native chart XML golden snapshots, slide structure | Open in real PowerPoint: verify editable charts, theme-coloured series, Segoe UI fit |
| **Excel (`.xlsx`)** | **No** (`libreoffice` not installed) | Python `zipfile` / XML tests (`tests/phase7/c4.rs`) | Verify workbook theme XML, number formats (Crore, %, bps, brackets), freeze panes, conditional formatting | Open in real Excel: verify zero repair prompts and print layout |
