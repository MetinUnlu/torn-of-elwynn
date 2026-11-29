# Where we left off (2026-11-29)

A short handoff for the next session (human or AI). The long-form designs live in
[`VISION.md`](VISION.md) chapter 8; the mod's history and rules are in [`AGENTS.md`](AGENTS.md).

## What you can play right now

`main` (and the exe in `target\play\`, built 2026-11-29 01:32) has everything from VISION 8.1-8.12
that is marked **[shipped]**: skills on `1 2 3 4 Q R`, Tab and click targeting, trigger gems, denser
roads, the Waypoints screen at the portal, return-where-you-left, the `M` map, Shop 2.0, affix tiers
(T1-T5), the Goldshire hub, the potion belt (`Shift+1..5`) and the 349-node tree. All 42 unit tests
passed. **None of it has been seen in a game window yet**: see the playtest checklist in AGENTS.md
("Next steps", item 0).

## Unbuilt work in progress (branch `mod/big-hero-test`, commit "WIP: ...")

Written and applied, **never compiled**: the build was stopped. The first step of the next session is
`cargo build --profile play -p warcraft-survivors` and
`cargo test --profile play --lib -p benilla-app survivors::`, then fix whatever the compiler says.

| Feature | Files | What it does | Test written |
|---|---|---|---|
| Tree second growth (VISION 8.10) | `tree.rs`, `save.rs` | two more wheel rings (7 + 5 per wing, 3 hybrid), six far keystones with prices, 2600 px canvas, `TREE_WORDS = 16` (1024 nodes), ~670 nodes; header buttons light up a stat family (Life, Defence, Crit, ...) | node count >= 640, no overlaps, every keystone has a price |
| Augment / Annul (VISION 8.8) | `items.rs`, `forge.rs` | Smith Argus adds one random affix if there is room, or removes one random ranked affix; gold only | annul a Rare bare, augment back to 3+3 |
| Loot filter (VISION 8.12) | `items.rs`, `combat.rs`, `mod.rs` | every drop gets a label class; `L` cycles Normal / Show all / Strict; hold `Alt` to see everything | label classes and visibility rules |
| Atlas (VISION 8.13) | `waypoint.rs`, `mod.rs`, `save.rs` | best boss tier per zone, 3 stars per zone (Tier 3/6/9 bosses), each star +1 passive point and +1% magic find; zones unlock along Elwynn -> Westfall -> Duskwood -> Stranglethorn -> Un'Goro -> Silithus (previous zone's Tier 2 boss) | unlock chain and star counting |

Likely compile snags to look at first: the `TreeUiBtn::Highlight` match in `skill_tree_input`,
`state` borrowed inside the tree builder's closures, and `loot_labels` now taking
`(Res<ButtonInput<KeyCode>>, Res<Run>)` as one tuple parameter.

**Playtest note for the atlas:** locking can surprise you. Any zone you have visited stays open, but
a fresh character can only travel to Elwynn (and its own start zone) until Elwynn's Tier 2 boss falls.

## Still to do (designed, not built)

- **Tree masteries** (VISION 8.10): a pick-one node per wing offering one of three effects.
- **Item bases with their own implicits** (VISION 8.8): e.g. Staff = spell damage, Sword = attack
  speed, Mace = flat damage, three bases per slot.
- **Potion drops with mods** (VISION 8.11): Seething, Bubbling, of Staunching, of Heat.
- **Map route notes** (VISION 8.7): draw a proposed road on the `M` map and save it to
  `mod-layouts/notes/<zone>.txt`; show the cursor's WoW coordinates.
- **Real towns for the last three zones** (VISION 8.4): Stranglethorn, Un'Goro and Silithus still use
  the camp; pick their real hubs on the stitched minimap.
- **Save the loot filter mode and the return point** across sessions.
- **Balance pass** after density, tiers and the bigger tree: monsters were already too weak for a
  geared hero (AGENTS item 29).

## Working notes

- The owner often games while the AI works: builds ran at below-normal CPU priority via a small
  PowerShell wrapper (set the process priority to `BelowNormal` before calling cargo; children
  inherit it). A build took 7 to 25 minutes depending on load.
- No game windows without asking; auto-mode tests need `BENILLA_HOME` (see AGENTS.md).
