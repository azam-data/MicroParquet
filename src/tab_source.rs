//! Where a tab's rows come from: one file, stacked files, a join or append of two tabs, or a tool's result.
//! Moved out of `models.rs` (v6 T1, the file size rule); `models` re-exports it.

use crate::models::*;
use std::path::PathBuf;

impl TabSource {
    /// The name a column has in the file when the schema renamed it (Phase 6 U1): the Column
    /// inspector says "From file: <name>". `None` when the column keeps its name or is not a
    /// column of a file (a result of a tool, a join).
    pub fn file_name_of(&self, final_name: &str) -> Option<String> {
        let from = |c: &IngestionConfig| c.columns.iter().find(|c| c.final_name() == final_name && c.name != final_name).map(|c| c.name.clone());
        match self {
            TabSource::SingleFile { config, .. } => from(config),
            TabSource::VerticalStack { files, .. } => files.iter().find_map(|(_, _, c)| from(c)),
            TabSource::SplitTable { base, .. } => base.file_name_of(final_name),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum TabSource {
    SingleFile {
        path: PathBuf,
        is_parquet: bool,
        config: IngestionConfig,
    },
    VerticalStack {
        files: Vec<(PathBuf, bool, IngestionConfig)>,
        include_source_col: bool,
    },
    JoinedTabs {
        left_source: Box<TabSource>,
        left_steps: Vec<TransformStep>,
        right_source: Box<TabSource>,
        right_steps: Vec<TransformStep>,
        join_kind: SqlJoinKind,
        join_keys: Vec<String>,
        right_cols_to_keep: Vec<String>,
        /// Keep the first right-side row per key instead of failing on duplicated keys.
        /// (TabSource is not serialised, so there is no serde attribute to add.)
        keep_first_duplicate_right: bool,
    },
    PeriodReconcile {
        prev_source: Box<TabSource>,
        prev_steps: Vec<TransformStep>,
        curr_source: Box<TabSource>,
        curr_steps: Vec<TransformStep>,
        key_col: String,
        bal_col: String,
        rate_col: Option<String>,
        cl_status_col: Option<String>,
    },
    /// The repricing-gap summary of a rate shock (Phase 4 V5): the tab's rows (its source and
    /// steps) put into repricing buckets, with the ΔNII of the shock in `spec`.
    #[cfg(feature = "banking")]
    RepricingGap {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::banking::RateShockSpec,
    },
    /// The liquidity gap ladder (Phase 4 V3): inflows and outflows of the chosen tabs by maturity bucket.
    #[cfg(feature = "banking")]
    GapLadder {
        inputs: Vec<GapTabInput>,
        preset: CustomBucketDef,
        cutoff_date: String,
        null_as_sight: bool,
        /// The limits read from `portable_data/gap_limits` when the tab was built.
        limits: Option<crate::banking::GapLimitsFile>,
        /// The behaviour profile applied (Phase 5 R2); `None` gives the Phase 4 ladder.
        behaviour: Option<crate::banking::GapBehaviour>,
    },
    /// The IRRBB cash-flow ladder (Phase 5 R1): the dated cash flows of the chosen tabs in the 19
    /// buckets of the Bangladesh Bank guideline, by currency.
    #[cfg(feature = "banking")]
    IrrbbLadder {
        inputs: Vec<CfTabInput>,
        cutoff_date: String,
        mode: crate::cashflow::CashFlowMode,
        scenario: crate::cashflow::Scenario,
        /// The behaviour profile used (its file name and content when the tab was built).
        behaviour: Option<(String, crate::behaviour::BehaviourFile)>,
        /// "Treat blank maturity as O/N".
        blank_maturity_on: bool,
    },
    /// The IFRS 9 summary (Phase 5 R7): ECL, regulatory provision, higher of and shortfall by grade
    /// group and by stage, from a tab that has the "IFRS 9 ECL" step's columns.
    #[cfg(feature = "banking")]
    EclSummary {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::ecl::EclSummarySpec,
    },
    /// The CL-1 summary (Phase 5 R5): the loans of a tab by loan category and grade group.
    #[cfg(feature = "banking")]
    Cl1Summary {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::cl1::Cl1Spec,
        /// The template when the tab was built (the tab and its Excel layout follow it).
        template: Box<crate::cl1::Cl1Template>,
    },
    /// LCR and NSFR from the GL balances of a tab (Phase 5 R6).
    #[cfg(feature = "banking")]
    Liquidity {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::liquidity::LiqSpec,
        /// The map as read when the tab was built, and its file name.
        map: Box<crate::liquidity::LiqMap>,
        map_file: String,
        view: LiquidityView,
    },
    /// The six-scenario IRRBB run (Phase 5 R3): `view` says which of its two tables this tab shows.
    #[cfg(feature = "banking")]
    Irrbb {
        inputs: Vec<CfTabInput>,
        spec: Box<crate::irrbb::IrrbbSpec>,
        view: IrrbbView,
    },
    /// The Mudaraba profit distribution of the Islamic window (Phase 6 P5): the deposit tab's rows
    /// (its source and steps), shared by the parameters of `portable_data/islamic`.
    #[cfg(feature = "banking")]
    MudarabaPool {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::islamic::MudarabaSpec,
    },
    /// The data-quality scorecard (Phase 6 P4): the rules run over the tab's rows (its source and steps).
    DqScorecard {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        rules: Box<crate::dq::DqRuleSet>,
        view: DqView,
    },
    /// Month-on-month variance (Phase 6 P3): the balances of two months by key, the interest
    /// effects, and the commentary; `view` says which of the two tables this tab shows.
    MomVariance {
        prev_source: Box<TabSource>,
        prev_steps: Vec<TransformStep>,
        curr_source: Box<TabSource>,
        curr_steps: Vec<TransformStep>,
        spec: crate::mom::MomSpec,
        view: MomView,
    },
    /// Top movers (Phase 13): for each month of the tab's data, the lines whose balance moved most against the month before.
    TopMovers {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::movers::MoversSpec,
    },
    /// The CL migration matrix of two months (Phase 4 V2).
    #[cfg(feature = "banking")]
    ClMigration {
        prev_source: Box<TabSource>,
        prev_steps: Vec<TransformStep>,
        curr_source: Box<TabSource>,
        curr_steps: Vec<TransformStep>,
        spec: crate::banking::ClMigrationSpec,
    },
    /// One table of "Split into master tables": the main table, a master or the split check, worked out from the rows of `base`
    /// (a file or stacked files) after `steps`.
    SplitTable {
        base: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::split_tables::SplitSpec,
        part: crate::split_tables::SplitPart,
    },
    /// A tab of a project that could not be opened (Phase 8 W4): no rows, nothing to export. The reason is
    /// shown in the main area; the project keeps the tab's recipe, so saving the project again does not lose it.
    Unavailable { reason: String },
    /// The model's Calendar (Phase 9 M2): one row per day from 1 January of `first_year` to 31 December of `last_year`, made from
    /// the model's settings. It has no file; the project keeps this recipe, not the rows.
    Calendar { settings: crate::dates::CalendarSettings, first_year: i32, last_year: i32 },
}

impl TabSource {
    /// Every file the table is read from, through joins and summaries (v6 T2: Refresh reads them again).
    pub fn files(&self) -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        self.add_files(&mut out);
        out
    }

    fn add_files(&self, out: &mut Vec<std::path::PathBuf>) {
        match self {
            TabSource::SingleFile { path, .. } => out.push(path.clone()),
            TabSource::VerticalStack { files, .. } => out.extend(files.iter().map(|f| f.0.clone())),
            TabSource::JoinedTabs { left_source, right_source, .. } => {
                left_source.add_files(out);
                right_source.add_files(out);
            }
            TabSource::PeriodReconcile { prev_source, curr_source, .. } | TabSource::MomVariance { prev_source, curr_source, .. } => {
                prev_source.add_files(out);
                curr_source.add_files(out);
            }
            #[cfg(feature = "banking")]
            TabSource::ClMigration { prev_source, curr_source, .. } => {
                prev_source.add_files(out);
                curr_source.add_files(out);
            }
            #[cfg(feature = "banking")]
            TabSource::GapLadder { inputs, .. } => inputs.iter().for_each(|i| i.source.add_files(out)),
            #[cfg(feature = "banking")]
            TabSource::IrrbbLadder { inputs, .. } => inputs.iter().for_each(|i| i.source.add_files(out)),
            #[cfg(feature = "banking")]
            TabSource::Irrbb { inputs, .. } => inputs.iter().for_each(|i| i.source.add_files(out)),
            #[cfg(feature = "banking")]
            TabSource::RepricingGap { source, .. }
            | TabSource::EclSummary { source, .. }
            | TabSource::Cl1Summary { source, .. }
            | TabSource::Liquidity { source, .. }
            | TabSource::MudarabaPool { source, .. } => source.add_files(out),
            TabSource::DqScorecard { source, .. } | TabSource::TopMovers { source, .. } => source.add_files(out),
            TabSource::SplitTable { base, .. } => base.add_files(out),
            TabSource::Unavailable { .. } | TabSource::Calendar { .. } => {}
        }
    }
}
