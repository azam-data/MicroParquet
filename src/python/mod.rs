//! v6 P1/P2: Python lives only here, behind this small interface.
//!
//! Pivotry does not install Python. A separate "Python pack" zip (built by
//! `tools/python_pack/build_pack.py`) is unpacked as `<data folder>/python`. `pack` finds that folder, reads its
//! `pack.json` and says in plain words whether Python can be used; `runner` runs a script on a table in a separate
//! process (Parquet in and out, time limit, cancel); `syntax` colours and tidies a script for the editor.
//!
//! Rules (CLAUDE.md, Python isolation): nothing here runs at start-up; the caller asks only when
//! a Python feature is opened. A missing or blocked Python never raises anything but a message.

pub mod pack;
pub mod runner;
pub mod syntax;

pub use pack::{
    check, check_in, message, pack_dir, probe_version, PackManifest, PackStatus, PACK_FORMAT,
    PYTHON_MAJOR_MINOR,
};
pub use runner::{run_script, run_step, RunError, RunResult, TIME_LIMIT};
