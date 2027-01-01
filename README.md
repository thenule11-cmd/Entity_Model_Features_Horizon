<div align="center">
  <img src="icon.png" alt="Entity Model Features logo" width="160" />
  <h1>Entity Model Features (EMF) — Horizon</h1>
  <p>A Horizon Rust native client mod (<code>.hmod</code>) inspired by <a href="https://github.com/Traben-0/Entity_Model_Features">Traben-0's Entity Model Features</a>.</p>
  <p>
    <img src="https://img.shields.io/badge/Horizon-native--mod-34d399" alt="Horizon native-mod" />
    <img src="https://img.shields.io/badge/Game-26.4.1-38bdf8" alt="Game 26.4.1" />
    <img src="https://img.shields.io/badge/API-0.2-blue" alt="API 0.2" />
    <img src="https://img.shields.io/badge/License-LGPL--3.0-yellow" alt="LGPL-3.0" />
  </p>
</div>

## Overview
Entity Model Features brings OptiFine Custom Entity Models (**CEM `.jem` / `.jpm`**) support, a math/animation expression evaluator, and a clean in-game configuration menu to **Horizon**.

## Features
- **CEM Parser & Resource Pack Scanner (`src/cem.rs`)** — Scans `resourcepacks/*/assets/minecraft/optifine/cem/` for `.jem` models and counts animation rules.
- **Animation Expression Evaluator (`src/expr.rs`)** — Pure-Rust recursive-descent evaluator supporting `+ - * / % ^`, comparisons, `&&`/`||`/`!`, ternaries, and functions (`sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `abs`, `sqrt`, `floor`, `ceil`, `round`, `frac`, `torad`, `todeg`, `min`, `max`, `clamp`, `lerp`, `pow`, `if`, `between`, `fmod`, `smooth`).
- **In-Game Settings GUI** — Press **`F7`** (rebindable) to toggle EMF options, adjust LOD distance and animation rate, or rescan packs.
- **HUD Badge & Debug Overlays** — Displays loaded CEM count on screen plus optional debug wireframes and pivot crosshairs.
- **Persistent Config** — Saved to `config/entity_model_features.txt`.

## Controls
| Key | Action |
| --- | --- |
| `F7` | Open / close EMF Settings (rebindable) |
| Unbound | Reload EMF Models (`emf_reload`) |

## Build & Check
Requires the Rust toolchain and `cargo-horizon-mod`:

```sh
cargo horizon-mod build
cargo horizon-mod check target/horizon-mod/entity_model_features-0.1.0.hmod****
