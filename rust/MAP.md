# Whole-App Port Map (`MN_Door`)

## Goal
Port `F:\App_Door\MN_Door_0.0.2.zip` into a 100% pure Rust standalone Windows desktop app (`F:\App_Door\dist\MN_Door.exe`) and pure Rust installer (`F:\App_Door\dist\MN_Door_Setup.exe`), backed by `rust-anything` equivalence verification.

## Decisions Index
See [DECISIONS.md](DECISIONS.md) (`ADR-001` through `ADR-007`) and [GLOSSARY.md](GLOSSARY.md).

## Units & Status

| Wave | Unit / Crate | Source Reference | Status | Verification |
| :--- | :--- | :--- | :--- | :--- |
| Wave 1 | `mn-formula-rs` | `door_studio.js` (formula, layer naming, arc/bounds/marquee math) | done | `691/691` recorded JS cases PASS; `clippy -D warnings` PASS |
| Wave 1 | `cli_ruby` harness + `app record`/`front-door` | `converter.rb`, `builder.rb` | done | `12/12` `rust-anything app replay` PASS |
| Wave 2 | `mn-door-model` | `door_library.json`, `dialog.rb`, `door_studio.js` schemas | done | `cargo test` (134 templates + Value=0) |
| Wave 2 | `mn-converter` | `converter.rb` + DXF import | done | `app replay --build` 12/12 + `cargo test` |
| Wave 2 | `mn-builder-export` | `builder.rb` + DXF CNC & OBJ export | done | `app replay --build` 12/12 + DXF round-trip + `cargo test` |
| Wave 2 | `core_cli` | Pure Rust CLI for recorded Ruby suite | done | `rust-anything app replay` **12/12 PASS** |
| Wave 3 | `app` (`MN_Door.exe`) | `door_studio.html/css/js`, `dialog.rb`, `door_manager.png` | done | `clippy -D warnings` + `cargo test` + `--self-check` PASS |
| Wave 3 | `installer` (`MN_Door_Setup.exe`) | Pure Rust Windows installer | done | `clippy -D warnings` + `--install`/`--uninstall`/PE check PASS |

## Out of Scope
- `trial_guard.rb` (dropped per `ADR-003`)
- SketchUp `.skp` binary file parsing (`Quét SKP`/`Từ SU` mapped to JSON/DXF per `ADR-002`)
- Runtime WebView / HTML / JS / Ruby (`ADR-001`)
