# Architectural Decisions (`MN_Door` Pure Rust Port)

## ADR-001: App Shape & UI
Status: accepted (2026-11-21)
Context: The original `MN_Door` ran inside SketchUp via `UI::HtmlDialog` (HTML/CSS/JS) and Ruby scripts. The user wants a 100% pure Rust standalone `.exe` desktop app without SketchUp, WebView, or Ruby dependencies at runtime.
Decision: Build a native Windows Desktop GUI using `eframe` + `egui` (`windows_subsystem = "windows"` in release), embedded icon from `door_manager.png`, and Vietnamese UTF-8 rendering via Windows system fonts (`segoeui.ttf` / `arial.ttf` / `tahoma.ttf`).
Consequences: Zero HTML/CSS/JS/WebView/Ruby at runtime. All CAD 2D tools, formula bar, cross-section canvas, template management, and exports are compiled into native machine code.

## ADR-002: SketchUp Feature Mapping
Status: accepted (2026-11-21)
Context: Original Ruby code called `Sketchup.active_model` for building 3D solids (`Vẽ Cánh`), importing `.skp`/`.dwg`/`.dxf` (`Từ SU`, `Quét SKP`, `Nhập CAD`).
Decision:
- `Vẽ Cánh` (`builder.rb`) maps to **Export CNC DXF** (`MN_*` layers, front & back faces, grouped & snapped chains) + **Export 3D `.obj`** (leaf solid + lock-edge marker + composite frame/rebate/casing honoring `Value = 0`).
- `Nhập CAD` (`converter.rb`) maps to a pure-Rust `.dxf` parser feeding the ported clustering, border stripping, lock-symbol stripping, and parametrization engine (`extract_cad_door_templates`).
- `Từ SU` & `Quét SKP` map to native file pickers (`rfd`) for **Import JSON**, **Export JSON**, and **Import DXF**.
Consequences: Works completely offline and standalone without SketchUp installed while preserving exact geometry, layer names, and `Value = 0` rules.

## ADR-003: Licensing & Data Storage
Status: accepted (2026-11-21)
Context: `trial_guard.rb` enforced a 7-day trial period. `door_library.json` (134 templates) shipped with the plugin, while user templates were saved in `C:\Users\Public\MN_Class\Settings\mn_door_templates.json`.
Decision: Drop `trial_guard.rb`. Embed `door_library.json` into the binary via `include_bytes!`. Read and write user templates at `C:\Users\Public\MN_Class\Settings\mn_door_templates.json` on Windows (`~/MN_Class_Shared/Settings/mn_door_templates.json` on Unix) using atomic temp+rename writes.
Consequences: Zero external asset folders required at runtime; full compatibility with MN_Class ecosystem template files.

## ADR-004: Directory Layout & `rust-anything` Verification
Status: accepted (2026-11-21)
Context: Porting requires verifiable equivalence against original JS and Ruby ground truth.
Decision:
- `F:\App_Door\reference\original\` holds verbatim extracted files (read-only).
- `F:\App_Door\reference\units_js\` holds pure ES module exports from `door_studio.js` for unit `bridge` -> `record` -> `diff` -> `gate` (float tolerance `1e-6`).
- `F:\App_Door\reference\cli_ruby\` holds a thin Ruby CLI harness wrapping verbatim `converter.rb` & `builder.rb` for `app record` -> `app front-door` -> `app wire` -> `app lift` (float tolerance `1e-6`).
- `F:\App_Door\rust\` holds the Cargo workspace (`mn-formula-rs`, `mn-door-model`, `mn-converter`, `mn-builder-export`, `core_cli`, `app`, `installer`).
- Enforce `Value = 0` everywhere (`hc=0`, `nc=0`, `kb=0`, `dk=0`, `gap=0`, `depth=0`, `markLockEdge=0` mean DISABLED).
Consequences: Every ported math, formula, converter, and builder rule is cross-checked against recorded ground truth.

## ADR-005: Deliverables & Pure Rust Installer
Status: accepted (2026-11-21)
Context: Target machine has no Inno Setup/WiX/NSIS installed; user asked for a real installable `.exe`.
Decision: Deliver `F:\App_Door\dist\MN_Door.exe` (standalone app) and `F:\App_Door\dist\MN_Door_Setup.exe` (pure Rust installer embedding `MN_Door.exe`, with both GUI and `--install` / `--uninstall` flags, installing to `%LOCALAPPDATA%\Programs\MN_Door\`, creating Desktop & Start Menu `.lnk` shortcuts, and registering `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\MN_Door`).
Consequences: Requires no admin elevation (UAC) and no third-party installer builders.

## ADR-006: Execution Cadence
Status: accepted (2026-11-21)
Context: User confirmed continuous execution across Waves 1 -> 2 -> 3.
Decision: Proceed continuously through Wave 1, Wave 2, and Wave 3, stopping only on unresolvable `diff` mismatches or unexpected blockers.
Consequences: Full end-to-end delivery with all unit gates and release checks verified before final report.

## ADR-007: Pure `x86_64-pc-windows-gnu` Toolchain & Verification Path
Status: accepted (2026-11-21)
Context: Host toolchain is `x86_64-pc-windows-gnu` (MSVC `link.exe`, `libnode.dll`, and `wasm-bindgen-cli` are not installed), while `rust-anything record` already captured 691 ground-truth JS cases in `mn-formula-rs/cases.jsonl` and `rust-anything app record/replay` works natively on GNU.
Decision: Keep `mn-formula-rs` as a pure Rust `rlib` crate verified against all 691 recorded `cases.jsonl` entries via `cargo test`, and verify Ruby `converter.rb` / `builder.rb` parity via `rust-anything app record` -> `app front-door` -> `app replay --build` against `mn-door-core-cli.exe`.
Consequences: Zero MSVC/Node DLL dependencies; full automated equivalence proofs on `x86_64-pc-windows-gnu`.
