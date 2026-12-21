//! v6 P1: Python lives only here, behind this small interface.
//!
//! Pivotry does not install Python. A separate "Python pack" zip (built by
//! `tools/python_pack/build_pack.py`) is unpacked as `<data folder>/python`. This module finds
//! that folder, reads its `pack.json` and says in plain words whether Python can be used.
//!
//! Rules (CLAUDE.md, Python isolation): nothing here runs at start-up; the caller asks only when
//! a Python feature is opened. A missing or blocked Python never raises anything but a message.

pub mod pack;

pub use pack::{
    check, check_in, message, pack_dir, probe_version, PackManifest, PackStatus, PACK_FORMAT,
    PYTHON_MAJOR_MINOR,
};
