Below is a setup I’ve used / seen work well: pin ROM suites as submodules, expose a headless runner API from your core emulator crate, and write cargo integration tests that (a) run ROMs under a cycle budget and (b) decide pass/fail using a couple of very cheap “signals” (LD B,B breakpoints + serial output + screenshot compare).

⸻

Repo layout + vendoring ROM suites

1) Add the suites as git submodules (pinned, reproducible)

This keeps your repo clean, attribution intact, and lets CI fetch exact commits.

Example:

your-emulator/
  crates/
    gb-core/            # CPU/MMU/PPU/APU etc (no windowing)
  tests/
    roms.rs             # integration tests (cargo test)
  third_party/
    gb-test-roms/       # Blargg mirror suite (compiled ROMs)
    mooneye-test-suite/ # sources; you can use prebuilt or build
    dmg-acid2/
    mealybug-tearoom-tests/

Good choices to vendor:
	•	retrio/gb-test-roms (Blargg suites are mirrored here)  ￼
	•	Gekkio/mooneye-test-suite  ￼
	•	mattcurrie/dmg-acid2  ￼
	•	mattcurrie/mealybug-tearoom-tests  ￼

CI tip: configure checkout to pull submodules (GitHub Actions has a submodules: recursive option).

Also: don’t ever vendor commercial game ROMs (e.g., Pokémon Red / Pokémon Blue). Keep tests to open test ROMs.

⸻

Headless runner API (gb-core)

Make your core crate export something like:
	•	Emu::new(rom_bytes, config) -> Emu
	•	Emu::step_instruction() -> StepInfo { pc, opcode, cycles }
	•	Emu::run_cycles(n) (optional)
	•	accessors for CPU regs (b,c,d,e,h,l), and a framebuffer ([u8; 160*144] in 2-bit shades is common)

Also add two “hooks” that tests can use without a UI:
	1.	Instruction hook (so we can detect LD B,B = opcode 0x40)
	2.	MMIO hook for serial writes (so we can capture test output)

A simple pattern is to implement these in your Bus/MMU:
	•	On write8(0xFF01, v) store SB
	•	On write8(0xFF02, v) if it becomes 0x81, treat it as “emit one char” (common in headless Blargg harnesses)  ￼

⸻

Cargo integration tests

dev-deps

In your workspace root Cargo.toml (or in gb-core), add:

[dev-dependencies]
walkdir = "2"
anyhow = "1"
image = "0.24"   # decode expected PNGs + compare

tests/roms.rs — a minimal harness

This is intentionally “boring and reliable”:

use anyhow::{bail, Context, Result};
use std::{fs, path::{Path, PathBuf}};
use walkdir::WalkDir;

// ----- glue to your emulator crate -----
use gb_core::{Emu, StepInfo, CpuRegs}; // adjust names

const MAX_CYCLES: u64 = 50_000_000; // per-ROM timeout guard

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome { Pass, Fail }

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn read_rom(path: &Path) -> Result<Vec<u8>> {
    Ok(fs::read(path).with_context(|| format!("read ROM: {}", path.display()))?)
}

// ---------- Completion condition #1: Mooneye pass/fail protocol ----------
fn mooneye_outcome_from_regs(regs: &CpuRegs) -> Option<Outcome> {
    // Mooneye defines:
    //  PASS: B/C/D/E/H/L = 3/5/8/13/21/34
    //  FAIL: B/C/D/E/H/L = 0x42 repeated
    // and uses LD B,B as a software breakpoint.  [oai_citation:5‡GitHub](https://github.com/Gekkio/mooneye-test-suite)
    let pass = [3u8,5,8,13,21,34];
    let fail = [0x42u8; 6];
    let got = [regs.b, regs.c, regs.d, regs.e, regs.h, regs.l];
    if got == pass { Some(Outcome::Pass) }
    else if got == fail { Some(Outcome::Fail) }
    else { None }
}

fn run_mooneye(rom: &[u8]) -> Result<Outcome> {
    let mut emu = Emu::new(rom, Default::default());

    let mut cycles: u64 = 0;
    let mut saw_breakpoint = 0u32;

    while cycles < MAX_CYCLES {
        let StepInfo { opcode, cycles: c, .. } = emu.step_instruction();
        cycles += c as u64;

        // `LD B,B` is opcode 0x40
        if opcode == 0x40 {
            saw_breakpoint += 1;
            if let Some(outcome) = mooneye_outcome_from_regs(&emu.cpu_regs()) {
                // Usually you’ll hit LD B,B twice (before/after serial),
                // but once you see the definitive register pattern, you can stop.  [oai_citation:6‡GitHub](https://github.com/Gekkio/mooneye-test-suite)
                return Ok(outcome);
            }
        }

        // Optional: if you want, also stop if you detect the classic "JR to itself" spin loop
        // after a breakpoint, but the regs check is already very robust.
        let _ = saw_breakpoint;
    }

    bail!("timeout running mooneye ROM");
}

// ---------- Completion condition #2: Blargg-style serial text output ----------
fn run_blargg_serial(rom: &[u8]) -> Result<String> {
    // The typical harness approach: when SC (0xFF02) is set to 0x81,
    // read SB (0xFF01) as a character and clear SC.  [oai_citation:7‡EmuDev](https://emudev.de/gameboy-emulator/testing-our-cpu/)
    let mut emu = Emu::new(rom, Default::default());

    let mut cycles: u64 = 0;
    let mut out = String::new();

    while cycles < MAX_CYCLES {
        let StepInfo { cycles: c, .. } = emu.step_instruction();
        cycles += c as u64;

        while let Some(ch) = emu.drain_serial_char() { // implement this convenience
            out.push(ch as char);
            // Many blargg tests print "Passed" / "Failed" / "successful" etc;
            // you can do a tolerant check here.
            if out.contains("Passed") || out.contains("passed") || out.contains("successful")
                || out.contains("Failed") || out.contains("failed")
            {
                break;
            }
        }

        if out.contains("Failed") || out.contains("failed") {
            return Ok(out);
        }
        if out.contains("Passed") || out.contains("passed") || out.contains("successful") {
            return Ok(out);
        }
    }

    bail!("timeout running blargg ROM (no decisive serial output captured)");
}

// ---------- Completion condition #3: screenshot compare (mealybug / acid2) ----------
fn run_until_ldbb_screenshot(rom: &[u8]) -> Result<Vec<u8>> {
    let mut emu = Emu::new(rom, Default::default());
    let mut cycles: u64 = 0;

    while cycles < MAX_CYCLES {
        let StepInfo { opcode, cycles: c, .. } = emu.step_instruction();
        cycles += c as u64;

        if opcode == 0x40 {
            // For Mealybug Tearoom, they explicitly say: take the screenshot when LD B,B is hit.  [oai_citation:8‡GitHub](https://github.com/mattcurrie/mealybug-tearoom-tests)
            return Ok(emu.framebuffer_rgba8888()); // implement conversion helper
        }
    }
    bail!("timeout waiting for LD B,B screenshot breakpoint");
}

// ----------------- actual cargo tests -----------------

#[test]
fn mooneye_acceptance_suite() -> Result<()> {
    let root = repo_root();
    let suite_dir = root.join("third_party/mooneye-test-suite/acceptance");

    // Run a small subset first (fast feedback), then expand.
    // You can filter file names here if you want.
    for entry in WalkDir::new(&suite_dir).into_iter().filter_map(|e| e.ok()) {
        if entry.path().extension().and_then(|s| s.to_str()) != Some("gb") { continue; }
        let rom = read_rom(entry.path())?;
        let out = run_mooneye(&rom)
            .with_context(|| format!("mooneye: {}", entry.path().display()))?;
        if out != Outcome::Pass {
            bail!("FAIL: {}", entry.path().display());
        }
    }
    Ok(())
}

#[test]
fn blargg_cpu_instrs_subset() -> Result<()> {
    let root = repo_root();
    let dir = root.join("third_party/gb-test-roms/cpu_instrs/individual");

    for entry in WalkDir::new(&dir).into_iter().filter_map(|e| e.ok()) {
        if entry.path().extension().and_then(|s| s.to_str()) != Some("gb") { continue; }
        let rom = read_rom(entry.path())?;
        let log = run_blargg_serial(&rom)?;
        if log.to_lowercase().contains("fail") {
            bail!("FAIL: {}\n{}", entry.path().display(), log);
        }
    }
    Ok(())
}

That’s enough structure to start running CPU/MMU/timer tests headlessly inside cargo test.

⸻

What completion conditions to implement first

In order of “most leverage for least code”:
	1.	A hard timeout (max cycles) so test failures don’t hang CI.
	2.	LD B,B breakpoint detection (opcode == 0x40), because multiple suites use it explicitly.
	•	Mooneye’s pass/fail protocol is literally “write magic bytes to B/C/D/E/H/L, then LD B,B”.  ￼
	•	Mealybug uses LD B,B as the point where you should capture the screenshot for automated comparison.  ￼
	3.	Serial “printf” capture via SB/SC (0xFF01/0xFF02) so you can run text-reporting ROMs without a PPU.  ￼
	4.	Screenshot compare (only once your PPU is producing stable frames):
	•	For Mealybug, screenshot at LD B,B and compare with expected images.  ￼
	•	For dmg-acid2, you compare against the reference image; it’s explicitly not a cycle-accurate timing torture test, so it’s a good early PPU target.  ￼

⸻

So… what is this “VM” technically called?

It’s a (Nintendo) Game Boy system emulator — more specifically:
	•	a CPU/ISA emulator for the LR35902 instruction set plus
	•	device emulation (memory map, timers, interrupts, PPU, cartridge mapper like MBC1, etc.)

That’s why “VM” feels close (it is virtualized hardware), but the standard term is emulator (or system emulator), not a managed VM like JVM/WASM.

If you want a crisp equivalence: it’s conceptually like a tiny QEMU-style system emulator, but for the Game Boy platform, implemented in Rust. And once it works, running Pokémon is simply “booting a commercial ROM on your emulated hardware.”

If you want, paste your current gb-core public API (even rough), and I’ll adapt the test harness code to your exact types so it drops in cleanly.