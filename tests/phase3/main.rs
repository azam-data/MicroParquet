//! Phase 3 tests (one test binary: each integration test file links all of Polars, about 1.5 GB in a debug build).

mod jobs;
mod l2;
mod l3;
mod l4;
mod l5;
mod r3;
mod t1;
mod t2;
mod t3;
mod t4;
mod t5;
mod t6;
mod fixes;
mod fixes2;
mod p4;

// Phase 4 tests live in tests/phase4/ but are compiled into this binary: every integration test
// binary links all of Polars, and the CI runner's disk is small.
#[path = "../phase4/common.rs"]
mod common;
#[cfg(feature = "banking")]
#[path = "../phase4/guide.rs"]
mod guide;
#[path = "../phase4/v1.rs"]
mod v1;
#[cfg(feature = "banking")]
#[path = "../phase4/v2.rs"]
mod v2;
#[cfg(feature = "banking")]
#[path = "../phase4/v3.rs"]
mod v3;
#[cfg(feature = "banking")]
mod v3_support {
    pub use crate::v3::two_bucket_preset;
    pub use micro_parquet::banking::*;
}
#[cfg(feature = "banking")]
#[path = "../phase4/v4.rs"]
mod v4;
#[cfg(feature = "banking")]
#[path = "../phase4/v5.rs"]
mod v5;
#[cfg(feature = "banking")]
#[path = "../phase4/r.rs"]
mod r;

// Phase 5 tests (tests/phase5/) are compiled into this binary too, for the same reason.
#[path = "../phase5/f0.rs"]
mod f0;
#[cfg(feature = "banking")]
#[path = "../phase5/a4.rs"]
mod a4;
#[cfg(feature = "banking")]
#[path = "../phase5/r1.rs"]
mod r1;
#[cfg(feature = "banking")]
#[path = "../phase5/r2.rs"]
mod r2;
#[cfg(feature = "banking")]
#[path = "../phase5/r3.rs"]
mod r3_p5;
#[cfg(feature = "banking")]
#[path = "../phase5/r4.rs"]
mod r4;
#[cfg(feature = "banking")]
#[path = "../phase5/r5.rs"]
mod r5;
#[cfg(feature = "banking")]
#[path = "../phase5/r6.rs"]
mod r6;
#[cfg(feature = "banking")]
#[path = "../phase5/r7.rs"]
mod r7;
#[cfg(feature = "banking")]
#[path = "../phase5/d9.rs"]
mod d9;
#[path = "../phase5/c2.rs"]
mod c2;
#[cfg(feature = "banking")]
#[path = "../phase5/guide.rs"]
mod guide5;

// Phase 6 tests (tests/phase6/) are compiled into this binary too.
#[path = "../phase6/u3.rs"]
mod u3;
#[path = "../phase6/u1.rs"]
mod u1;
#[path = "../phase6/u5.rs"]
mod u5;
#[path = "../phase6/u7.rs"]
mod u7;
#[cfg(feature = "banking")]
#[path = "../phase6/p1.rs"]
mod p1;
#[cfg(feature = "banking")]
#[path = "../phase6/p2.rs"]
mod p2;
#[path = "../phase6/p3.rs"]
mod p3;
#[path = "../phase6/p4.rs"]
mod p4_dq;
#[cfg(feature = "banking")]
#[path = "../phase6/p5.rs"]
mod p5_islamic;
#[cfg(feature = "banking")]
#[path = "../phase6/p6.rs"]
mod p6_stress;
#[path = "../phase6/k2.rs"]
mod k2;
#[path = "../phase6/k3.rs"]
mod k3;
#[path = "../phase6/k4.rs"]
mod k4;
#[path = "../phase6/l2.rs"]
mod l2_pdf;
#[cfg(feature = "banking")]
#[path = "../phase6/guide.rs"]
mod guide6;

// Phase 7 tests (tests/phase7/) are compiled into this binary too.
#[path = "../phase7/c0.rs"]
mod p7_c0;
#[path = "../phase7/c1.rs"]
mod p7_c1;
#[path = "../phase7/c2.rs"]
mod p7_c2;
#[path = "../phase7/d.rs"]
mod p7_d;
#[path = "../phase7/c3.rs"]
mod p7_c3;
#[path = "../phase7/c4.rs"]
mod p7_c4;
#[cfg(feature = "banking")]
#[path = "../phase7/c5.rs"]
mod p7_c5;
#[cfg(feature = "banking")]
#[path = "../phase7/f.rs"]
mod p7_f;
#[cfg(feature = "banking")]
#[path = "../phase7/c6.rs"]
mod p7_c6;
#[cfg(feature = "banking")]
#[path = "../phase7/c7.rs"]
mod p7_c7;
#[cfg(feature = "banking")]
#[path = "../phase7/c8.rs"]
mod p7_c8;
#[cfg(feature = "banking")]
#[path = "../phase7/g.rs"]
mod p7_g;
#[cfg(feature = "banking")]
#[path = "../phase7/r.rs"]
mod p7_r;
#[path = "../phase7/s.rs"]
mod p7_s;

// Phase 8 tests (tests/phase8/) are compiled into this binary too.
#[path = "../phase8/common8.rs"]
mod common8;
#[cfg(feature = "banking")]
#[path = "../phase8/p7_baseline.rs"]
mod p7_baseline;
#[path = "../phase8/w0.rs"]
mod p8_w0;
#[path = "../phase8/w1.rs"]
mod p8_w1;
#[path = "../phase8/w2.rs"]
mod p8_w2;
#[path = "../phase8/q.rs"]
mod p8_q;
#[cfg(feature = "banking")]
#[path = "../phase8/w3.rs"]
mod p8_w3;
#[path = "../phase8/w5.rs"]
mod p8_w5;
#[path = "../phase8/w6.rs"]
mod p8_w6;
#[cfg(feature = "banking")]
#[path = "../phase8/w4.rs"]
mod p8_w4;
#[path = "../phase8/w7.rs"]
mod p8_w7;
#[path = "../phase8/w10.rs"]
mod p8_w10;
#[path = "../phase8/w9.rs"]
mod p8_w9;
#[path = "../phase8/w11_baseline.rs"]
mod p8_w11_baseline;
#[path = "../phase8/w11.rs"]
mod p8_w11;
#[path = "../phase8/w8.rs"]
mod p8_w8;

// Phase 9 tests (tests/phase9/) are compiled into this binary too.
#[cfg(feature = "banking")]
#[path = "../phase9/p8_baseline.rs"]
mod p9_p8_baseline;
#[cfg(feature = "banking")]
#[path = "../phase9/b0.rs"]
mod p9_b0;
#[path = "../phase9/p1.rs"]
mod p9_p1;
#[path = "../phase9/p2.rs"]
mod p9_p2;
#[path = "../phase9/m0.rs"]
mod p9_m0;
#[path = "../phase9/m1.rs"]
mod p9_m1;
#[path = "../phase9/m2.rs"]
mod p9_m2;
#[path = "../phase9/m3.rs"]
mod p9_m3;
#[path = "../phase9/closing.rs"]
mod p9_closing;
#[path = "../phase9/slicers.rs"]
mod slicers;
#[path = "../phase9/m4.rs"]
mod p9_m4;
#[path = "../phase9/m5.rs"]
mod p9_m5;
#[path = "../phase9/m6.rs"]
mod p9_m6;

// Phase 10 tests (tests/phase10/) are compiled into this binary too.
#[path = "../phase10/p9_baseline.rs"]
mod p10_p9_baseline;
#[path = "../phase10/d0.rs"]
mod p10_d0;
#[path = "../phase10/c0.rs"]
mod p10_c0;
#[path = "../phase10/d1.rs"]
mod p10_d1;
#[path = "../phase10/d2.rs"]
mod p10_d2;
#[path = "../phase10/d3.rs"]
mod p10_d3;
#[path = "../phase10/d4.rs"]
mod p10_d4;
#[path = "../phase10/d5.rs"]
mod p10_d5;
#[path = "../phase10/r1.rs"]
mod p10_r1;
#[path = "../phase10/r2.rs"]
mod p10_r2;
#[path = "../phase10/x1.rs"]
mod p10_x1;
#[path = "../phase10/x2.rs"]
mod p10_x2;
#[path = "../phase10/x3.rs"]
mod p10_x3;
#[path = "../phase10/d9.rs"]
mod p10_d9;
#[path = "../phase10/ui.rs"]
mod p10_ui;
#[path = "../phase10/fb.rs"]
mod p10_fb;

// Phase 11 tests (tests/phase11/) are compiled into this binary too.
#[path = "../phase11/s1.rs"]
mod p11_s1;
#[path = "../phase11/f1.rs"]
mod p11_f1;
#[path = "../phase11/b1.rs"]
mod p11_b1;
#[path = "../phase11/p1.rs"]
mod p11_p1;

// Phase 12 tests (tests/phase12/) are compiled into this binary too.
#[path = "../phase12/a1.rs"]
mod p12_a1;
#[path = "../phase12/w2.rs"]
mod p12_w2;
#[path = "../phase12/t1.rs"]
mod p12_t1;
#[path = "../phase12/t2.rs"]
mod p12_t2;
#[path = "../phase12/t3.rs"]
mod p12_t3;
#[path = "../phase12/t4.rs"]
mod p12_t4;
#[path = "../phase12/w4.rs"]
mod p12_w4;

// Phase 13 tests (tests/phase13/) are compiled into this binary too.
#[path = "../phase13/d1.rs"]
mod p13_d1;
#[path = "../phase13/m1.rs"]
mod p13_m1;
#[path = "../phase13/v1.rs"]
mod p13_v1;
#[path = "../phase13/n1.rs"]
mod p13_n1;

// Phase 14 tests (tests/phase14/) are compiled into this binary too.
#[path = "../phase14/a1.rs"]
mod p14_a1;
#[path = "../phase14/a2.rs"]
mod p14_a2;
#[path = "../phase14/m1.rs"]
mod p14_m1;

mod ob1_pivotry;
mod ds1_tokens;
mod ds2_dashboard;
mod ds4_kit;
mod ds6_explore;
mod ds7_exports;
mod ob2_connectors;
mod ob3a_shell;
mod ob3b_charts;
mod ob3c_report_studio;
mod ob4_release;
mod ob2p_pdf_publications;
mod ob3d_formula_measures;
mod ob_charts_bc;
