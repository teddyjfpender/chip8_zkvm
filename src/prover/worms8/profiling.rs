//! Profiling utilities for WORMS-8 prover.
//!
//! This module provides tracing initialization for profiling the prover.
//!
//! # Usage
//!
//! ## Standard Output (fmt)
//!
//! Set `RUST_LOG` environment variable to control verbosity:
//!
//! ```bash
//! RUST_LOG=info cargo run --features stwo --release -- \
//!     worms8 test.w8 --steps 1000 --prove --profile
//! ```
//!
//! ## Chrome Trace Format
//!
//! Generate a trace file for `chrome://tracing`:
//!
//! ```bash
//! RUST_LOG=info WORMS8_CHROME_TRACE=1 cargo run --features stwo --release -- \
//!     worms8 test.w8 --steps 1000 --prove --profile
//! ```
//!
//! Then open `chrome://tracing` in Chrome and load `worms8_trace.json`.
//!
//! ## Flamegraph
//!
//! Generate CPU flamegraph using `cargo flamegraph`:
//!
//! ```bash
//! # Install flamegraph tool
//! cargo install flamegraph
//!
//! # Generate flamegraph (requires sudo on macOS for dtrace)
//! sudo cargo flamegraph --features stwo --release --bin chip8-stwo-vm -- \
//!     worms8 test.w8 --steps 1000 --prove
//!
//! # View in browser
//! open flamegraph.svg
//! ```
//!
//! # Expected Timing Breakdown
//!
//! For a typical game session:
//!
//! | Phase | Expected % | Description |
//! |-------|-----------|-------------|
//! | Trace Generation | 5-15% | VM state -> columnar format |
//! | Twiddle Precompute | 2-5% | FFT preparation |
//! | Commitment (Tree 1) | 20-30% | Merkle tree of main trace |
//! | LogUp Generation | 15-25% | Interaction trace computation |
//! | Commitment (Tree 2) | 10-15% | Merkle tree of interaction |
//! | FRI Proving | 25-40% | Polynomial commitment protocol |
//! | Proof of Work | 1-5% | Grinding (POW_BITS dependent) |

use std::sync::{Mutex, OnceLock};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

/// Guard for Chrome trace writer that ensures flush on drop.
///
/// This is stored in a static to prevent the guard from being dropped
/// while profiling is active. Uses OnceLock + Mutex for thread-safe access.
static CHROME_GUARD: OnceLock<Mutex<Option<tracing_chrome::FlushGuard>>> = OnceLock::new();

/// Initialize tracing for profiling.
///
/// This function should be called once at program startup when profiling is enabled.
/// It reads environment variables to determine the output format:
///
/// - `RUST_LOG`: Controls log level filter (default: `info`)
/// - `WORMS8_CHROME_TRACE`: If set, generates Chrome trace file instead of fmt output
///
/// # Chrome Trace Output
///
/// When `WORMS8_CHROME_TRACE` is set, a file named `worms8_trace.json` is created
/// in the current directory. This file can be loaded in `chrome://tracing` for
/// interactive visualization.
///
/// # Notes
///
/// This function is idempotent - calling it multiple times has no effect after
/// the first call.
pub fn init_tracing() {
    // Use OnceLock to ensure single initialization
    CHROME_GUARD.get_or_init(|| {
        let filter = EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new("info"));

        if std::env::var("WORMS8_CHROME_TRACE").is_ok() {
            // Chrome trace format for chrome://tracing
            let (chrome_layer, guard) = tracing_chrome::ChromeLayerBuilder::new()
                .file("worms8_trace.json")
                .include_args(true)
                .build();

            tracing_subscriber::registry()
                .with(chrome_layer)
                .with(filter)
                .init();

            eprintln!("Profiling enabled: Chrome trace will be written to worms8_trace.json");

            // Return the guard wrapped in a Mutex
            Mutex::new(Some(guard))
        } else {
            // Standard fmt output to stderr
            tracing_subscriber::registry()
                .with(fmt::layer().with_target(true).with_thread_ids(true))
                .with(filter)
                .init();

            eprintln!("Profiling enabled: tracing output to stderr (set RUST_LOG for verbosity)");

            // No guard needed for fmt output
            Mutex::new(None)
        }
    });
}

/// Flush and finalize the Chrome trace (if active).
///
/// This is called automatically on program exit, but can be called manually
/// to ensure the trace is written before a specific point.
pub fn flush_trace() {
    if let Some(guard_mutex) = CHROME_GUARD.get() {
        if let Ok(mut guard_opt) = guard_mutex.lock() {
            if let Some(guard) = guard_opt.take() {
                drop(guard);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // Note: Can't easily test init_tracing since it uses Once and global state.
    // Integration testing is done via CLI with --profile flag.

    #[test]
    fn test_module_compiles() {
        // Smoke test - module compiles correctly
        assert!(true);
    }
}
