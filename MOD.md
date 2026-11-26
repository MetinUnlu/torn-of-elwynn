# Local mod: handoff and status

**Read this first.** This checkout is a **personal, local-only mod** of *Azeroth Survivors*, a free fan
game by Aethus, running on the benilla engine. The goal is a Path of Exile / Diablo-style game in the
WoW setting, played locally by the owner and their brother (no multiplayer yet).

## Ground rules

- **Local only.** Never push to `origin`, never open PRs (AGENTS.md's PR/`main`/realm process is
  the upstream fork's and does **not** apply here). Work on the local branch `mod/big-hero-test`.
- **Never modify, extract-and-redistribute or publish WoW data.** The game reads Blizzard's MPQs at
  runtime from `..\Data`; that folder stays untouched. Don't claim the data; don't ship it.
- Keep changes in `crates/benilla-app/src/survivors/` (prefer new files) and mark them with a
  `Local mod:` comment. Touch engine crates only when needed (one so far, see below).
- The owner is new to game dev (data scientist / full-stack). Explain simply; show screenshots.

## Folder layout (`D:\Games\AzerothSurvivors\`)

| path | what |
|---|---|
| `AzerothSurvivors.exe` | Aethus's original build. **Not** built from this repo (different, older code). |
| `Data\` | WoW 1.12.1 MPQs, **trimmed** (only `patch*.MPQ`). Read-only for us. |
| `benilla-config\` | the original exe's settings. Don't write to it. |
| `azeroth-survivors-re\` | this repo (clone of github.com/OutThisLife/azeroth-survivors-re). |
| `azeroth-survivors-re\benilla-config\` | **our** build's settings (git-ignored), seeded from the original. |

## Build and run (Windows, Git Bash)

```bash
export PATH="$HOME/.cargo/bin:$PATH"          # cargo is installed but not on PATH by default
cargo build --profile play -p warcraft-survivors   # first build ~17 min; after a change ~1-5 min
```

Play it: `.\play-mod.ps1` (PowerShell, from the repo root). It sets `WOW_DATA=..\Data` and runs
`target\play\warcraft-survivors.exe`. Settings live in `.\benilla-config\` (start zone in
`survivors-pick.txt`: `class race sex map`, e.g. `6 1 0 5` = Mage, Human, male, Elwynn).

### Testing without a human: auto mode + screenshots

```bash
S=<scratch dir>; mkdir -p "$S"
WOW_DATA="D:/Games/AzerothSurvivors/Data" WOW_SURVIVORS_AUTO=Mage WOW_SURVIVORS_MAP=elwynn \
  WOW_SURVIVORS_SHOTS="$S" timeout 100 ./target/play/warcraft-survivors.exe > "$S.log" 2>&1
sed 's/\x1b\[[0-9;]*m//g' "$S.log" | grep -E 'survivors::auto|panic|Path not found' | tail
```

- **Always pass `WOW_SURVIVORS_MAP=elwynn`**: without it auto mode picks map 0 (The Barrens), which
  is missing from the trimmed data, so it hangs on the loading screen **and saves that pick**.
  If that happens, write `6 1 0 5` back into `benilla-config/survivors-pick.txt`.
- Auto mode (`survivors/auto.rs`) hunts the nearest camp, spends tree points randomly, and at ~70 s
  opens the character screen once and saves `character.png`. `shot-NNN.png` every 6 s.
- A game window pops up on the owner's screen during a run. Ask before running if they may be in a
  meeting.
- `BENILLA_HOME=<dir>` points the build at another settings folder.

### Data facts (trimmed Data folder)

- Zones that load: **Elwynn Forest (5), Westfall (11), Duskwood (12), Gurubashi Arena (4), Fire Plume
  Ridge (3), Gates of Ahn'Qiraj (2)**. The other 10 in `data::MAPS` hang on the loading screen.
- Many baked NPC body textures are missing; see the engine fix below.
- Inspect the data: `cargo run -q --profile play -p benilla-formats --example list_chain -- <substr> [ext]`
  and `-p benilla-mpq --example mpqcat -- <archive.MPQ> '<path>'`. `GameObjectDisplayInfo.dbc` was
  parsed with a small Python WDBC reader (id = u32 at 0, model path = string offset at 4).
- Useful `GameObjectDisplayInfo` ids present: 2614 GoldPilesmall01 (gold), 5511 Sack01 (gear drop),
  259 TreasureChest01 (skill drop), 51 TitanChest, crates 31/113/275, barrels 32/288, 248 ArathiRock01,
  299 ElwynnRock1, 251 haystack01, 280-284 ElwynnBush*, 134 RockWallRubble, 291 ElwynnMineCart.
- 2151 `Interface\Icons\INV_*` icons are present (used for items).

## What the mod changed so far (branch `mod/big-hero-test`)

1. **Camps instead of the horde** (`enemies.rs`): packs stand guard around the battleground (inside
   the zone's `leash` radius), wake together at ~16 yd (20 boss, 40 if hurt), give up past ~48 yd and
   walk home. Cleared camps respawn out of sight. Bosses make camp on the old clock
   (`data::BOSS_EVERY_SECS`, 135 s). "Camp cleared!" banner.
2. **Gold** drops as gold piles; `Run::gold`; HUD shows `Kills N    Gold N`.
3. **Free camera by default** (`hero.rs` `CamMode::Orbit`); C locks it. Drag-orbit only while Playing.
4. **Engine fix** (`crates/benilla-formats/src/creatures.rs`): a baked NPC atlas missing from the
   chain falls back to the live composite (otherwise character bodies, including the hero, drew only
   hair + gear). Native-only (`cfg(not(wasm32))`).
5. **Items** (`items.rs`): gear for 6 slots (Weapon, Head, Chest, Hands, Feet, Ring), WoW quality
   colours (white/green/blue/purple = 0/1/2/3 extra rolls plus one implicit per slot), bonuses use
   `data::Stat` with the same units as the passives (`items::apply`). Skills drop as items (class
   pool) into **6 skill slots**; a duplicate ranks the skill up (max 8). `Run::sync_abilities` rebuilds
   `run.abilities` from the slots. 24-slot bag; sell = right-click. Drop rates: gear 10%, skill 5%,
   bosses always both.
6. **Passive tree** (`tree.rs`): 19 nodes (Power up, Haste right, Defence left, 3 bridges, 3
   notables), `Run::tree` bitmask, `Run::points`. **Each level = 1 point; level-up cards are no
   longer used** (`cards.rs` and `Phase::LevelUp` are still in the code, just never entered).
7. **Character screen** (`sheet.rs`, `Phase::Character`, key I or Tab): gear, skills, bag, stats,
   tree; tooltips via `hud::TipFor::{Gear, Skill, Bag, Node}` (`item_tip`, `node_tip` in `hud.rs`).
8. `HERO_SCALE` constant in `hero.rs` (the 10x giant test worked; it's 1.0 now).
9. `play-mod.ps1` launcher; `CONTROLS.md` updated.

## Known issues / not verified

- Clicking in the character screen (equip / take off / sell / take node) was **not** tested by hand.
- Ground drop models (sack, chest, gold pile) not seen in a screenshot yet.
- Skills may drop too often (4 extra in the first minute of one run).
- The free camera often ends up inside tree canopies (no camera collision yet).
- Some humanoid enemies (Defias) look naked: their clothing textures are missing from the data.
- Early game is easy for a ranged Mage (the test hero was never hit).
- The 15-minute victory timer (`data::VICTORY_SECS`) is still on.
- The menu still lists zones that can't load.

## Next step (agreed with the owner): collision and map paths

The engine has full WoW world collision that survivors mode never uses. The hero only follows
`terrain_height_under`, so he walks through trees, fences and houses.

1. **Hero collision**: in `hero.rs` `drive_hero` (~lines 186-290) move with
   `benilla_world::collision::WorldCollision::slide_body` (see `crates/benilla-world/src/collision.rs`;
   `body_filter`, `MoveAndSlideConfig`), using a capsule about `HERO_RADIUS`. Elwynn/Goldshire's
   fences, houses and trunks then make natural paths.
2. **Monster collision**: cheaper casts (`cast_body`/`ray_body`) in `enemies.rs` `move_enemies`;
   watch performance with ~40 enemies. Maybe steer around blockers rather than full slide.
3. **Camera**: `cast_camera` in `place_camera` to pull in before walls; consider fading canopies.
4. **Own props**: `units::spawn_object(display id)` with the ids above, placed from a small layout
   file per zone (a new data file, not WoW data). Check whether GameObjects get colliders.
5. **Hide existing doodads** in chosen spots via a filter in the world's doodad spawner (code-side,
   data untouched).

After that: balancing, a skill-drop rate tweak, hiding unloadable zones in the menu, and maybe
replacing the 15-minute timer with zone goals.
