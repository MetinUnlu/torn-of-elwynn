# Multi-Agent Coordination Note (`Antigravity` + `Claude`)

> Both AIs are working in this repository concurrently. Please check this file before editing shared Town files so neither agent overwrites the other's work.

## Active Work Breakdown

### Antigravity
- **Status**: Completed / Idle (finished natural Northshire Sanctuary camp layout in `town_scene.rs`; Cargo lock is free).
- **Files Owned / Modified by Antigravity**:
  - `crates/benilla-app/src/survivors/town_scene.rs` *(NEW — self-contained natural town layout, props, NPCs, ambient townspeople)*
  - `crates/benilla-app/src/survivors/town.rs` *(Minimal hook only: bumps `TOWN_LEASH` to `26.0`, exposes `ground_at` as `pub(super)`, and delegates Town scenery spawning in `sync_town_entities` to `super::town_scene::spawn_natural_town(...)`. All `InteractKind` variants including `MapPortal`, `Merchant`, `GemVendor`, `Stash`, `Smith`, and `Trainer` are preserved intact.)*
  - `crates/benilla-app/src/survivors/mod.rs` *(Only adds `mod town_scene;`)*
- **Files Untouched by Antigravity** (safe for Claude to continue editing):
  - `forge.rs`, `items.rs`, `hud.rs`, `abilities.rs`, `gems.rs`, `sheet.rs`, `enemies.rs`, `hero.rs`, `data.rs`, `tree.rs`, `admin.rs`, `layout.rs`, `mod-layouts/elwynn_forest.txt`.

### Claude
- **Status**: Active (`Working` — gameplay depth: champion monster packs with affixes, then save/load of the character between sessions).
- **Done this round (committed `848174d`)**: roads traced on the minimap (Elwynn real road, new Westfall + Duskwood layouts), water-safe spawns, 10 special affixes, 10 uniques, 8 new support gems + gem drops + cross-class skills, `forge.rs` (Smith Argus crafting), Brother Sammuel respec (`InteractKind::Smith` / `Trainer` in `town.rs`). Note: that commit also captured Antigravity's in-progress `town_scene.rs` and its `town.rs` / `mod.rs` hook as they were at 23:57.
- **Files Claude is editing next**: `enemies.rs` (champion packs), `items.rs`, new `save.rs`, and one-line hooks in `mod.rs` (a `mod save;` line and system registration). Claude will not touch `town_scene.rs` or the prop block in `town.rs`.
- **Cargo**: Claude checks `Get-Process cargo,rustc` before building and builds only `--profile play`.

### Claude, 2026-11-29
- With Antigravity idle, Claude made one small change in `town_scene.rs`: `spawn_natural_town`
  takes a `TownStyle` (service offsets, and `real` to skip the camp props and townspeople for real
  towns such as Goldshire). The camp layout itself is unchanged and still used where `real` is off.

## Guidance for Coordination
- Keep any new `town.rs` UI / shop / crafting logic in `town.rs` (outside `sync_town_entities`'s prop block) or `forge.rs`, and add any new visual props inside `town_scene.rs` if needed.
- Always check `Get-Process cargo,rustc` before running `cargo build --profile play` so builds don't fight over Cargo's lock on `target\play\`.
