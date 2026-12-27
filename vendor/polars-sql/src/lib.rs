//! Polars SQL
//! This crate provides a SQL interface for Polars DataFrames
#![allow(warnings, ambiguous_glob_imports)] // Changed from 0.43.1: Cargo hides the warnings of a downloaded library, not of a folder
mod context;
pub mod function_registry;
mod functions;
pub mod keywords;
mod sql_expr;
mod table_functions;
mod types;

pub use context::SQLContext;
pub use sql_expr::sql_expr;
