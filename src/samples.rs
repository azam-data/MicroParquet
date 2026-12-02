//! OB2.3: Built-in offline general-BI sample datasets for Pivotry (and available in MicroParquet).
//!
//! Zero external files or network access required — every sample constructs a deterministic
//! Polars `DataFrame` in memory so users can open, pivot, chart, or Auto-explore immediately.

use polars::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleDataset {
    RetailSales,
    SaasSubscriptions,
    RegionalBudget,
}

impl SampleDataset {
    pub const ALL: [SampleDataset; 3] = [
        SampleDataset::RetailSales,
        SampleDataset::SaasSubscriptions,
        SampleDataset::RegionalBudget,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SampleDataset::RetailSales => "Retail Sales (Multi-Region)",
            SampleDataset::SaasSubscriptions => "SaaS Subscriptions & ARR",
            SampleDataset::RegionalBudget => "Regional Plan vs Actual",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            SampleDataset::RetailSales => "12-month orders across regions, channels, and product lines with revenue & margin.",
            SampleDataset::SaasSubscriptions => "Monthly recurring revenue, plan tiers, churn rates, and customer segments.",
            SampleDataset::RegionalBudget => "Departmental budget vs actual spend and variance across quarters.",
        }
    }

    pub fn build(self) -> DataFrame {
        match self {
            SampleDataset::RetailSales => build_retail_sales(),
            SampleDataset::SaasSubscriptions => build_saas_subscriptions(),
            SampleDataset::RegionalBudget => build_regional_budget(),
        }
    }
}

fn build_retail_sales() -> DataFrame {
    let regions = ["North", "South", "East", "West"];
    let categories = ["Hardware", "Software", "Services"];
    let channels = ["Direct", "Partner", "Online"];
    let months = [
        "2026-01-31", "2026-02-28", "2026-03-31", "2026-04-30",
        "2026-05-31", "2026-06-30", "2026-07-31", "2026-08-31",
        "2026-09-30", "2026-10-31", "2026-11-30", "2026-12-31",
    ];
    let mut dt = Vec::new();
    let mut reg = Vec::new();
    let mut cat = Vec::new();
    let mut ch = Vec::new();
    let mut rev = Vec::new();
    let mut margin = Vec::new();

    for (mi, &m) in months.iter().enumerate() {
        for (ri, &r) in regions.iter().enumerate() {
            for (ci, &c) in categories.iter().enumerate() {
                let channel = channels[(mi + ri + ci) % channels.len()];
                let base = 45_000.0 + (ri as f64) * 12_500.0 + (ci as f64) * 9_000.0;
                let growth = 1.0 + (mi as f64) * 0.035;
                dt.push(m);
                reg.push(r);
                cat.push(c);
                ch.push(channel);
                rev.push((base * growth).round());
                margin.push(28.0 + (ci as f64) * 14.0 + (ri as f64) * 1.5);
            }
        }
    }

    df!(
        "order_date" => dt,
        "region" => reg,
        "category" => cat,
        "channel" => ch,
        "revenue" => rev,
        "margin_pct" => margin,
    )
    .expect("retail_sales df")
}

fn build_saas_subscriptions() -> DataFrame {
    let plans = ["Starter", "Growth", "Enterprise"];
    let segments = ["SMB", "Mid-Market", "Enterprise"];
    let months = ["2026-07-31", "2026-08-31", "2026-09-30", "2026-10-31"];
    let mut dt = Vec::new();
    let mut plan = Vec::new();
    let mut seg = Vec::new();
    let mut arr = Vec::new();
    let mut churn = Vec::new();

    for (mi, &m) in months.iter().enumerate() {
        for (pi, &p) in plans.iter().enumerate() {
            for (si, &s) in segments.iter().enumerate() {
                dt.push(m);
                plan.push(p);
                seg.push(s);
                arr.push(80_000.0 * (pi as f64 + 1.0) * (1.0 + mi as f64 * 0.05) + si as f64 * 15_000.0);
                churn.push((3.8 - pi as f64 * 0.9 - si as f64 * 0.3).max(0.5));
            }
        }
    }

    df!(
        "as_of_date" => dt,
        "plan" => plan,
        "segment" => seg,
        "arr_amount" => arr,
        "churn_rate" => churn,
    )
    .expect("saas df")
}

fn build_regional_budget() -> DataFrame {
    df!(
        "quarter" => &["2026-Q1", "2026-Q1", "2026-Q2", "2026-Q2", "2026-Q3", "2026-Q3", "2026-Q4", "2026-Q4"],
        "department" => &["Engineering", "Sales", "Engineering", "Sales", "Marketing", "Operations", "Engineering", "Marketing"],
        "region" => &["EMEA", "NA", "APAC", "EMEA", "NA", "APAC", "NA", "EMEA"],
        "budget_amount" => &[420_000.0, 310_000.0, 440_000.0, 330_000.0, 190_000.0, 260_000.0, 460_000.0, 210_000.0],
        "actual_amount" => &[408_000.0, 325_000.0, 452_000.0, 318_000.0, 184_000.0, 255_000.0, 449_000.0, 224_000.0],
    )
    .expect("budget df")
}
