//! One module per screen (Phase 3 R1). `theme` holds every colour and size token.

pub mod assistant;
#[cfg(feature = "banking")]
pub mod audit;
pub mod auto_order;
pub mod batch;
#[cfg(feature = "banking")]
pub mod buckets;
pub mod calc_column;
pub mod change;
pub mod calendar;
pub mod chart_filters;
pub mod colour_picker;
pub mod chart;
pub mod chart_render;
pub mod chart_looks;
pub mod chart_studio;
pub mod chart_builder;
pub mod chart_tab;
pub mod drill;
#[cfg(feature = "banking")]
pub mod cl_migration;
pub mod columns;
pub mod commands;
pub mod conditional;
#[cfg(feature = "banking")]
pub mod curves;
pub mod dash_table;
pub mod dashboard;
pub mod dashboard_design;
pub mod dashboard_export;
pub mod dq;
pub mod emoji;
#[cfg(feature = "banking")]
pub mod duration;
pub mod frame_guard;
pub mod export;
pub mod save_dialog;
pub mod filter;
#[cfg(feature = "banking")]
pub mod ftp;
#[cfg(feature = "banking")]
pub mod behaviour_profile;
#[cfg(feature = "banking")]
pub mod cashflow_ladder;
#[cfg(feature = "banking")]
pub mod gap_ladder;
#[cfg(feature = "banking")]
pub mod irrbb;
pub mod jobs;
pub mod join;
#[cfg(feature = "banking")]
pub mod limits;
pub mod model;
pub mod model_calendar;
pub mod model_measures;
pub mod mom;
pub mod movers;
#[cfg(feature = "banking")]
pub mod mudaraba;
pub mod clean_breaks;
pub mod window_kit;
#[cfg(feature = "banking")]
pub mod classify_overdue;
#[cfg(feature = "banking")]
pub mod cl1_summary;
#[cfg(feature = "banking")]
pub mod ifrs9;
#[cfg(feature = "banking")]
pub mod liquidity;
pub mod pdf_maker;
pub mod pdf_wizard;
pub mod colpick;
#[cfg(feature = "banking")]
pub mod pick;
pub mod normaliser;
pub mod pivot;
pub mod pivot_bar;
pub mod library;
pub mod visuals_shelf;
pub mod pivot_builder;
pub mod pivot_value_ui;
pub mod pivot_layout;
pub mod prelude;
pub mod project;
#[cfg(feature = "banking")]
pub mod provision;
#[cfg(feature = "banking")]
pub mod rate_band;
#[cfg(feature = "banking")]
pub mod rate_shock;
pub mod packs;
pub mod runs;
#[cfg(feature = "banking")]
pub mod reconcile;
pub mod schema;
pub mod shell;
pub mod analytics;
pub mod model_flow;
pub mod sort;
pub mod sort_lists;
pub mod split_date;
pub mod stack;
pub mod status;
pub mod step_edit;
pub mod steps;
pub mod table;
pub mod tabs;
pub mod tile;
pub mod v6;
pub mod value_picker;
pub mod zoom;
#[cfg(test)]
mod cell_cache_tests;
#[cfg(test)]
mod export_tests;
#[cfg(test)]
mod frame_guard_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod render_tests_p4;
#[cfg(test)]
mod render_tests_p5;
#[cfg(test)]
mod render_tests_p6;
#[cfg(test)]
mod render_tests_p7;
#[cfg(test)]
mod render_tests_p8;
#[cfg(test)]
mod render_tests_p9;
#[cfg(test)]
mod render_tests_p10;
#[cfg(test)]
mod render_tests_r;
#[cfg(test)]
mod render_tests_ui;
#[cfg(test)]
mod render_tests_fb;
#[cfg(test)]
mod render_tests_p14;
#[cfg(test)]
mod ds0_harness;
#[cfg(test)]
mod ds0_bench;
pub mod kit;
pub mod motion;
pub mod shell6;
pub mod charts_abc;
#[cfg(test)]
mod ds2_tests;
#[cfg(test)]
mod ds3_tests;
#[cfg(test)]
mod ds4_tests;
#[cfg(test)]
mod ds5_tests;
#[cfg(test)]
mod ds8_tests;
#[cfg(test)]
mod ob3a_tests;
#[cfg(test)]
mod r3_tests;
#[cfg(test)]
mod r4_tests;
#[cfg(test)]
mod f2_tests;
#[cfg(test)]
mod r6_tests;
#[cfg(test)]
mod v6_s1_tests;
#[cfg(test)]
mod v6_s1_match_tests;
#[cfg(test)]
mod v6_s2_tests;
#[cfg(test)]
mod v6_s3_tests;
#[cfg(test)]
mod v6_s4_tests;
#[cfg(test)]
mod v6_d1_tests;
#[cfg(test)]
mod v6_q3b_tests;
#[cfg(test)]
mod v6_d2_tests;
#[cfg(test)]
mod v6_rs_tests;
#[cfg(test)]
mod v6_t1_tests;
#[cfg(test)]
mod v6_refresh_tests;
#[cfg(test)]
mod v6_prerelease_tests;
#[cfg(test)]
mod v6_leftovers_tests;
#[cfg(test)]
mod v6_t2_tests;
#[cfg(test)]
mod v6_q4_tests;
#[cfg(test)]
mod v6_d3_tests;
#[cfg(test)]
mod v6_e1_tests;
#[cfg(test)]
mod v6_e2_tests;
#[cfg(test)]
mod v6_e3_tests;
#[cfg(test)]
mod v6_e4_tests;
#[cfg(test)]
mod v6_ed_tests;
#[cfg(test)]
mod v6_g4_tests;
#[cfg(test)]
mod v6_g5_tests;
#[cfg(test)]
mod v6_p2_tests;
#[cfg(test)]
mod v6_p3_tests;
#[cfg(test)]
mod v6_p5_tests;
#[cfg(test)]
mod v6_g2_tests;
#[cfg(test)]
mod v6_sources_tests;
#[cfg(test)]
mod v6_g3a_tests;
#[cfg(test)]
mod v6_g3b_tests;
#[cfg(test)]
mod v6_g3c_tests;
#[cfg(test)]
mod v6_g3d_tests;
#[cfg(test)]
mod v6_g3e_tests;
#[cfg(test)]
mod v6_d4_tests;
#[cfg(test)]
mod v6_d5_tests;
#[cfg(test)]
mod v6_d6_tests;
#[cfg(test)]
mod pixel_cover_tests;
#[cfg(test)]
mod v6_px_tests;
#[cfg(test)]
mod v6_m1_tests;
#[cfg(test)]
mod v6_m2_tests;
#[cfg(test)]
mod v6_m3_tests;
#[cfg(test)]
mod v6_q2_tests;
#[cfg(test)]
mod v6_t3_tests;
#[cfg(test)]
mod v6_t4_tests;
#[cfg(test)]
mod v6_t6_tests;
#[cfg(test)]
mod v6_wave_d_tests;
#[cfg(test)]
mod v6_designs_tests;
#[cfg(test)]
mod v6_recipes_tests;
#[cfg(test)]
mod v6_walk_tests;
#[cfg(test)]
mod v6_ow_tests;
#[cfg(test)]
mod v6_fb_tests;
#[cfg(test)]
mod v6_nb_tests;
#[cfg(test)]
mod v6_nick_tests;
#[cfg(test)]
mod v6_wg_tests;
#[cfg(test)]
mod v6_ob_tests;
#[cfg(test)]
mod v6_split_tests;
#[cfg(test)]
mod v6_profile_tests;
#[cfg(test)]
mod v6_sort_drag_tests;
#[cfg(test)]
mod v6_t5_tests;
#[cfg(test)]
mod v6_u2_tests;
#[cfg(test)]
mod v6_ord_tests;
#[cfg(test)]
mod v6_vf_tests;
#[cfg(test)]
mod v6_sw_tests;
#[cfg(test)]
mod v6_u3_tests;
#[cfg(test)]
mod v6_q3_tests;
#[cfg(test)]
mod v6_everyday_tests;
#[cfg(test)]
mod v6_b1_tests;
#[cfg(test)]
mod v6_slicer_tests;
#[cfg(test)]
mod v6_b2_tests;
#[cfg(test)]
mod v6_v1_tests;
#[cfg(test)]
mod v6_v2_tests;
#[cfg(test)]
mod v6_v3_tests;
#[cfg(test)]
mod v6_v4_tests;
#[cfg(test)]
mod v6_slides_tests;
#[cfg(test)]
mod v6_r1_tests;
#[cfg(test)]
mod v6_r2_tests;
#[cfg(test)]
mod u2_tests;
#[cfg(test)]
mod u3_tests;
#[cfg(test)]
mod u4_tests;
#[cfg(test)]
mod r10_tests;
#[cfg(test)]
mod r11_tests;
#[cfg(test)]
mod r12_tests;
#[cfg(test)]
mod r13_tests;
#[cfg(test)]
mod r14_tests;
#[cfg(test)]
mod r15_tests;
#[cfg(test)]
mod r16_tests;
#[cfg(test)]
mod r16b_tests;
#[cfg(test)]
mod r16c_tests;
#[cfg(test)]
mod r21_tests;
#[cfg(test)]
mod s1_tests;
#[cfg(test)]
mod s2_tests;
#[cfg(test)]
mod s3_tests;
#[cfg(test)]
mod v6_viewer_tests;
#[cfg(all(test, feature = "banking"))]
mod v6_bb_fetch_tests;
#[cfg(test)]
mod v6_web_import_tests;
#[cfg(test)]
mod v6_project_data_tests;
#[cfg(test)]
mod r17_tests;
#[cfg(test)]
mod r20_tests;
#[cfg(test)]
mod tests;
pub mod theme;
pub mod theme_dashboard;
pub mod theme_controls;
pub mod theme_builders;
pub mod theme_datapage;
pub mod theme_dialog;
pub mod theme_kpis;
pub mod theme_measures;
pub mod theme_pdf;
pub mod theme_pivots;
pub mod theme_report;
pub mod theme_slides;
pub mod theme_sources;
pub mod theme_steplog;
pub mod theme_gallery;
pub mod theme_visuals;

use crate::ui::prelude::*;

/// What a tool modal asks the app to do after it was drawn this frame.
pub struct ModalOutcome {
    /// Close the modal.
    pub close: bool,
    /// A step to add to the active tab (second field: into a new tab).
    pub step: Option<(TransformStep, bool)>,
}

impl MicroParquetApp {
    pub(crate) fn render_active_tool_modal(&mut self, ctx: &egui::Context) {
        // v6 D3: the Quick Analytics drawer is drawn here (app.rs may not grow)
        self.render_quick_analytics(ctx);
        self.render_pivot_table_ask(ctx);
        self.render_refresh_problems(ctx);
        self.render_recovery(ctx);
        // a design at full size covers everything, and its Esc comes first
        self.render_full_design(ctx);
        self.take_chart_builder_request();
        if self.active_tool == ActiveToolModal::None {
            return;
        }

        // a dialog starts with a new value picker and the lists as they are on disk
        if self.picker_tool != self.active_tool {
            self.picker = PickerPanel::default();
            self.picker_tool = self.active_tool;
            self.sort_lists.reload();
        }
        // An edit belongs to the modal it was opened in.
        if self.editing.as_ref().is_some_and(|e| e.tool != self.active_tool) {
            self.editing = None;
        }
        // While a step is edited, its modal lists the columns that step sees.
        let avail_cols = match &self.editing {
            Some(ed) => ed.columns.clone(),
            None => self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default(),
        };

        // Default the side picker whenever the column set changes (not every frame, so a
        // deliberate "none" choice sticks): first column named like side/direction.
        #[cfg(feature = "banking")]
        if matches!(
            self.active_tool,
            ActiveToolModal::RateShockSim | ActiveToolModal::DurationAnalysis
        ) && self.shock.side_cols_seen != avail_cols
        {
            self.shock.side_cols_seen = avail_cols.clone();
            self.shock.side_col = rate_shock::default_side_column(&avail_cols);
        }

        let cols = avail_cols;
        // Esc closes the dialog, like its Cancel button. Not while a text box, a drop-down list or a pop-up has the keyboard (Esc
        // closes that first, the next Esc the dialog), and not for the two dialogs that read Esc themselves. Read before the
        // dialog is drawn, because egui lets go of a text box's keyboard when Esc arrives.
        let own_esc = matches!(self.active_tool, ActiveToolModal::ChartBuilder | ActiveToolModal::PivotBuilder);
        let esc_busy = own_esc || self.command_open || ctx.egui_wants_keyboard_input() || egui::Popup::is_any_open(ctx);
        let esc_close = !esc_busy && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut outcome = match self.active_tool {
            ActiveToolModal::FilterRows => self.render_filter_modal(ctx, cols),
            ActiveToolModal::SortRows => self.render_sort_modal(ctx, cols),
            ActiveToolModal::ColourPicker => self.render_colour_picker_modal(ctx, cols),
            ActiveToolModal::ProjectSources => self.render_project_sources_modal(ctx, cols),
            ActiveToolModal::ProjectSave => self.render_project_save_modal(ctx, cols),
            ActiveToolModal::ProjectPrompt => self.render_project_prompt_modal(ctx, cols),
            ActiveToolModal::ProjectRecent => self.render_project_recent_modal(ctx, cols),
            ActiveToolModal::ModelLinks => self.render_model_links_modal(ctx, cols),
            ActiveToolModal::ModelKeyCheck => self.render_model_key_check_modal(ctx, cols),
            ActiveToolModal::ModelTables => self.render_model_tables_modal(ctx, cols),
            ActiveToolModal::ModelNoProject => self.render_model_no_project_modal(ctx, cols),
            ActiveToolModal::ModelCalendar => self.render_model_calendar_modal(ctx, cols),
            ActiveToolModal::ModelAsOf => self.render_model_as_of_modal(ctx, cols),
            ActiveToolModal::ModelMeasures => self.render_model_measures_modal(ctx, cols),
            ActiveToolModal::SplitDate => self.render_split_date_modal(ctx, cols),
            ActiveToolModal::DataTool => self.render_data_tool_modal(ctx),
            ActiveToolModal::Parameters => self.render_parameters_modal(ctx),
            ActiveToolModal::ChartGallery => self.render_gallery_modal(ctx),
            ActiveToolModal::ChartBuilder => self.render_chart_builder(ctx, cols),
            ActiveToolModal::ChartSave => self.render_chart_save_modal(ctx, cols),
            ActiveToolModal::ChartOpen => self.render_chart_open_modal(ctx, cols),
            ActiveToolModal::ChartBook => self.render_chart_book_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::Mudaraba => self.render_mudaraba_modal(ctx, cols),
            ActiveToolModal::DqScorecard => self.render_dq_modal(ctx, cols),
            ActiveToolModal::MomVariance => self.render_mom_modal(ctx, cols),
            ActiveToolModal::TopMovers => self.render_movers_modal(ctx, cols),
            ActiveToolModal::SplitTables => self.render_split_tables_modal(ctx),
            ActiveToolModal::Packs => self.render_packs_modal(ctx, cols),
            ActiveToolModal::SaveRun => self.render_save_run_modal(ctx, cols),
            ActiveToolModal::SavedRuns => self.render_saved_runs_modal(ctx, cols),
            ActiveToolModal::ManageColumns => self.render_columns_modal(ctx, cols),
            ActiveToolModal::ConditionalCol => self.render_conditional_modal(ctx, cols),
            ActiveToolModal::MathFormula => self.render_calc_modal(ctx, cols),
            ActiveToolModal::NormalizeEntity => self.render_normaliser_modal(ctx, cols),
            ActiveToolModal::CleanLineBreaks => self.render_clean_breaks_modal(ctx, cols),
            ActiveToolModal::GroupByPivot => self.render_pivot_modal(ctx, cols),
            ActiveToolModal::PivotBuilder => self.render_pivot_builder(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::MaturityBucket => self.render_buckets_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::RateBand => self.render_rate_band_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::RateShockSim => self.render_rate_shock_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::DurationAnalysis => self.render_duration_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::LoanProvision => self.render_provision_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::ClassifyOverdue => self.render_classify_overdue_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::Cl1Summary => self.render_cl1_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::Liquidity => self.render_liquidity_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::IfrsEcl => self.render_ifrs9_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::LoanLimitUtil => self.render_limits_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::FtpCurveMap => self.render_ftp_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::BankingAudit => self.render_audit_modal(ctx, cols),
            ActiveToolModal::StackFiles => self.render_stack_modal(ctx, cols),
            ActiveToolModal::JoinTabs => self.render_join_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::ReconcilePeriods => self.render_reconcile_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::ClMigration => self.render_cl_migration_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::GapLadder => self.render_gap_ladder_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::IrrbbLadder => self.render_cf_ladder_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::IrrbbSix => self.render_irrbb_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::BehaviourProfile => self.render_behaviour_modal(ctx, cols),
            #[cfg(feature = "banking")]
            ActiveToolModal::YieldCurves => self.render_curves_modal(ctx, cols),
            ActiveToolModal::SaveMacro => self.render_save_macro_modal(ctx, cols),
            ActiveToolModal::PythonCodePreview => self.render_python_preview_modal(ctx, cols),
            ActiveToolModal::MultiTabExport => self.render_multi_export_modal(ctx, cols),
            ActiveToolModal::SplitByColumn => self.render_split_modal(ctx, cols),
            ActiveToolModal::None => ModalOutcome { close: false, step: None },
        };

        outcome.close |= esc_close;
        self.apply_modal_outcome(Some(ctx), outcome);
        // U3: a gallery card, a suggestion or a saved chart closes its dialog and opens the chart dialog
        self.take_chart_builder_request();
        // a step chosen in the model's set-up (the strip or Back / Next)
        self.apply_flow_goto();
    }

    /// What the app does with what a tool dialog asked for: add or replace the step, then close it. `ctx` is the window the
    /// edit banner is drawn in (none where nothing is drawn).
    pub(crate) fn apply_modal_outcome(&mut self, ctx: Option<&egui::Context>, outcome: ModalOutcome) {
        if let Some((step, new_tab)) = outcome.step {
            if self.editing.is_some() {
                // Edit in place: the step is replaced in its own tab (never a new tab).
                self.save_edited_step(step);
            } else {
                self.push_step_to_active_tab(step, new_tab);
            }
        }
        // the IFRS 9 summary opens after the step was added to the tab it reads
        #[cfg(feature = "banking")]
        if let Some(source) = self.pending_ecl_summary.take() {
            self.create_tab_from_source_with("IFRS 9 summary".to_string(), source, Vec::new(), HashMap::new(), None);
        }
        if let Some(ctx) = ctx {
            self.render_edit_banner(ctx);
        }
        if outcome.close {
            self.active_tool = ActiveToolModal::None;
            self.editing = None;
            // "Insert after" applies to the step this modal produced, never to a later one.
            self.insert_after = None;
        }
    }
}
