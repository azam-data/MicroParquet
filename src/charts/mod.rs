//! Chart studio (Phase 7): one chart model, three renderers. `spec` describes a chart, `calc` turns a
//! tab into `ChartData` on the worker, `data` holds the table and its transforms (shares, running sums,
//! waterfall steps, heatmap matrices), `colours` the stored colour map and `tokens` the design system.

pub mod axis;
pub mod bullet;
pub mod calc;
pub mod catlabels;
pub mod closing;
pub mod colours;
pub mod data;
pub mod data_table;
pub mod echarts;
pub mod extended;
pub mod extended_data;
pub mod gallery;
pub mod labels;
pub mod layout;
pub mod library;
pub mod looks;
pub mod pdf;
pub mod pack;
pub mod picture;
pub mod python;
#[cfg(feature = "banking")]
pub mod samples;
mod slice;
pub mod spec;
pub mod suggest;
pub mod svg;
#[cfg(feature = "banking")]
pub mod templates;
pub mod thumbnail;
pub mod tokens;
pub mod visual;
pub mod visual_draw;
pub mod visual_filters;
pub mod maps;
pub mod wave_a;
pub mod wave_b;
pub mod wave_d;
pub mod wave_d_data;
pub mod xlsx;
