//! DS2.5: Built-in dashboard and A4 page layout templates (template gallery).
//!
//! All coordinates are in page units (width = `PAGE_W` = 1000, snapped to `SNAP` = 10, gap = 10–20)
//! so every template produces a clean, non-overlapping `DashPage` shared by both Pivotry and MicroParquet.

use crate::dashboard::{DashPage, DashRect, PageLayout, Slot, SlotKind, PAGE_H, PAGE_W};

/// Page orientation / aspect category for a gallery template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateForm {
    Screen16x10,
    A4Landscape,
    A4Portrait,
}

impl TemplateForm {
    pub fn page_height(self) -> f64 {
        match self {
            TemplateForm::Screen16x10 => PAGE_H, // 625.0
            TemplateForm::A4Landscape => 710.0,  // ~210/297 * 1000 snapped to 10
            TemplateForm::A4Portrait => 1410.0,  // ~297/210 * 1000 snapped to 10
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TemplateForm::Screen16x10 => "Screen (16:10)",
            TemplateForm::A4Landscape => "A4 Landscape",
            TemplateForm::A4Portrait => "A4 Portrait",
        }
    }
}

/// One built-in layout template in the DS2 gallery.
#[derive(Clone, Debug)]
pub struct LayoutTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub form: TemplateForm,
    pub slots: Vec<Slot>,
}

fn slot(name: &str, kind: SlotKind, x: f64, y: f64, w: f64, h: f64) -> Slot {
    Slot { name: name.to_string(), kind, rect: DashRect { x, y, w, h } }
}

impl LayoutTemplate {
    /// Materialises this template as a ready-to-fill `DashPage` with `PageLayout::Free` and
    /// pre-placed non-overlapping `Slot`s.
    pub fn to_dash_page(&self, page_id: &str) -> DashPage {
        let ph = self.form.page_height();
        DashPage {
            id: page_id.to_string(),
            title: self.name.to_string(),
            layout: PageLayout::Free,
            page_h: if (ph - PAGE_H).abs() < 0.5 { None } else { Some(ph) },
            slots: self.slots.clone(),
            ..Default::default()
        }
    }
}

/// Returns the 7 built-in dashboard & A4 templates.
pub fn builtin_templates() -> Vec<LayoutTemplate> {
    vec![
        // 1. KPI row (4 cards) + 2×2 grid
        LayoutTemplate {
            id: "kpi_2x2",
            name: "KPI row + 2×2 grid",
            description: "Four headline KPI cards across the top with a balanced 2×2 visual grid underneath.",
            form: TemplateForm::Screen16x10,
            slots: vec![
                slot("KPI 1", SlotKind::Kpi, 20.0, 20.0, 230.0, 120.0),
                slot("KPI 2", SlotKind::Kpi, 260.0, 20.0, 230.0, 120.0),
                slot("KPI 3", SlotKind::Kpi, 500.0, 20.0, 230.0, 120.0),
                slot("KPI 4", SlotKind::Kpi, 740.0, 20.0, 240.0, 120.0),
                slot("Chart top-left", SlotKind::Chart, 20.0, 150.0, 470.0, 220.0),
                slot("Chart top-right", SlotKind::Chart, 500.0, 150.0, 480.0, 220.0),
                slot("Chart bottom-left", SlotKind::Chart, 20.0, 380.0, 470.0, 220.0),
                slot("Summary table", SlotKind::Pivot, 500.0, 380.0, 480.0, 220.0),
            ],
        },
        // 2. Sidebar KPI rail + hero trend + 2 breakdowns
        LayoutTemplate {
            id: "filter_hero",
            name: "Sidebar + hero trend",
            description: "Left metric stack beside a wide hero trend chart and two supporting breakdowns.",
            form: TemplateForm::Screen16x10,
            slots: vec![
                slot("Headline KPI 1", SlotKind::Kpi, 20.0, 20.0, 240.0, 180.0),
                slot("Headline KPI 2", SlotKind::Kpi, 20.0, 210.0, 240.0, 180.0),
                slot("Headline KPI 3", SlotKind::Kpi, 20.0, 400.0, 240.0, 200.0),
                slot("Hero trend", SlotKind::Chart, 280.0, 20.0, 700.0, 310.0),
                slot("Breakdown A", SlotKind::Chart, 280.0, 340.0, 340.0, 260.0),
                slot("Breakdown B", SlotKind::Pivot, 640.0, 340.0, 340.0, 260.0),
            ],
        },
        // 3. Variance bridge page
        LayoutTemplate {
            id: "variance_bridge",
            name: "Variance bridge",
            description: "Three summary KPIs over a full-width waterfall bridge and a top-drivers detail table.",
            form: TemplateForm::Screen16x10,
            slots: vec![
                slot("Prior period", SlotKind::Kpi, 20.0, 20.0, 310.0, 110.0),
                slot("Current period", SlotKind::Kpi, 340.0, 20.0, 310.0, 110.0),
                slot("Net variance", SlotKind::Kpi, 660.0, 20.0, 320.0, 110.0),
                slot("Variance bridge", SlotKind::Chart, 20.0, 140.0, 960.0, 240.0),
                slot("Top movers table", SlotKind::Pivot, 20.0, 390.0, 960.0, 210.0),
            ],
        },
        // 4. Regional mix & ranking
        LayoutTemplate {
            id: "regional_mix",
            name: "Regional mix & ranking",
            description: "KPI strip, ranked horizontal bar chart, share donut, and full breakdown table.",
            form: TemplateForm::Screen16x10,
            slots: vec![
                slot("Total", SlotKind::Kpi, 20.0, 20.0, 310.0, 110.0),
                slot("Top segment", SlotKind::Kpi, 340.0, 20.0, 310.0, 110.0),
                slot("Growth", SlotKind::Kpi, 660.0, 20.0, 320.0, 110.0),
                slot("Top-10 ranking", SlotKind::Chart, 20.0, 140.0, 560.0, 240.0),
                slot("Share mix", SlotKind::Chart, 590.0, 140.0, 390.0, 240.0),
                slot("Region detail", SlotKind::Pivot, 20.0, 390.0, 960.0, 210.0),
            ],
        },
        // 5. Executive summary (6-tile)
        LayoutTemplate {
            id: "executive_summary",
            name: "Executive summary",
            description: "Calm 6-tile overview: three KPIs, two side-by-side charts, and one executive table.",
            form: TemplateForm::Screen16x10,
            slots: vec![
                slot("KPI 1", SlotKind::Kpi, 20.0, 20.0, 310.0, 120.0),
                slot("KPI 2", SlotKind::Kpi, 340.0, 20.0, 310.0, 120.0),
                slot("KPI 3", SlotKind::Kpi, 660.0, 20.0, 320.0, 120.0),
                slot("Primary visual", SlotKind::Chart, 20.0, 150.0, 470.0, 220.0),
                slot("Secondary visual", SlotKind::Chart, 500.0, 150.0, 480.0, 220.0),
                slot("Summary table", SlotKind::Pivot, 20.0, 380.0, 960.0, 220.0),
            ],
        },
        // 6. Board-pack A4 landscape
        LayoutTemplate {
            id: "board_pack_a4_landscape",
            name: "Board pack (A4 landscape)",
            description: "Print-ready A4 landscape page with 4 KPIs, 2×2 visuals, and commentary space.",
            form: TemplateForm::A4Landscape,
            slots: vec![
                slot("KPI 1", SlotKind::Kpi, 20.0, 20.0, 230.0, 120.0),
                slot("KPI 2", SlotKind::Kpi, 260.0, 20.0, 230.0, 120.0),
                slot("KPI 3", SlotKind::Kpi, 500.0, 20.0, 230.0, 120.0),
                slot("KPI 4", SlotKind::Kpi, 740.0, 20.0, 240.0, 120.0),
                slot("Chart 1", SlotKind::Chart, 20.0, 150.0, 470.0, 260.0),
                slot("Chart 2", SlotKind::Chart, 500.0, 150.0, 480.0, 260.0),
                slot("Table", SlotKind::Pivot, 20.0, 420.0, 620.0, 270.0),
                slot("Key notes", SlotKind::Any, 650.0, 420.0, 330.0, 270.0),
            ],
        },
        // 7. Monthly brief A4 portrait
        LayoutTemplate {
            id: "monthly_brief_a4_portrait",
            name: "Monthly brief (A4 portrait)",
            description: "Vertical A4 report page with two headline KPIs, hero chart, commentary, and flowing table.",
            form: TemplateForm::A4Portrait,
            slots: vec![
                slot("Headline KPI 1", SlotKind::Kpi, 20.0, 20.0, 470.0, 160.0),
                slot("Headline KPI 2", SlotKind::Kpi, 510.0, 20.0, 470.0, 160.0),
                slot("Hero chart", SlotKind::Chart, 20.0, 200.0, 960.0, 420.0),
                slot("Commentary", SlotKind::Any, 20.0, 640.0, 960.0, 200.0),
                slot("Summary table", SlotKind::Pivot, 20.0, 860.0, 960.0, 520.0),
            ],
        },
    ]
}

/// Verifies every slot lies within `(0..=PAGE_W, 0..=page_h)` and no two slots overlap.
pub fn validate_template(t: &LayoutTemplate) -> Result<(), String> {
    let ph = t.form.page_height();
    for s in &t.slots {
        let r = s.rect;
        if r.x < 0.0 || r.y < 0.0 || r.w <= 0.0 || r.h <= 0.0 || r.x + r.w > PAGE_W || r.y + r.h > ph {
            return Err(format!("template '{}' slot '{}' out of bounds: {r:?} (page {PAGE_W}x{ph})", t.id, s.name));
        }
    }
    for i in 0..t.slots.len() {
        for j in (i + 1)..t.slots.len() {
            let a = t.slots[i].rect;
            let b = t.slots[j].rect;
            let overlap = a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
            if overlap {
                return Err(format!("template '{}' slots '{}' and '{}' overlap", t.id, t.slots[i].name, t.slots[j].name));
            }
        }
    }
    Ok(())
}
