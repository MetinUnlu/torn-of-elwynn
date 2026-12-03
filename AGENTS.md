# LOCAL MOD: read this first (handoff and status)

**Read this first.** This checkout is a **personal, local-only mod** of *Azeroth Survivors*, a free fan
game by Aethus, running on the benilla engine. The goal is a Path of Exile / Diablo-style game in the
WoW setting, played locally by the owner and their brother (no multiplayer yet).

> **Active Parallel Work (`AI_COORDINATION.md`)**: Antigravity is concurrently working alongside Claude on a natural Northshire Sanctuary town overhaul (`town_scene.rs` + minimal hook in `town.rs` / `mod.rs`), leaving gameplay/items/forge/hud/enemies untouched. See [`AI_COORDINATION.md`](AI_COORDINATION.md) for owned files and Cargo lock etiquette.

> **Game Design & Roadmap**: See [`VISION.md`](VISION.md) for the full ARPG design bible (separate Northshire town hub, 60–80 pack highways, STR/AGI/INT + temporary item scaling, 180-node skill tree, 3D paperdoll inventory, PoE support gems, and roadmap).

## Ground rules

- **Push only to the owner's repo, never to `origin`.** The owner's GitHub repo is
  **MetinUnlu/torn-of-elwynn** (git remote `fork`). `origin` is the original author's repo
  (OutThisLife/azeroth-survivors-re): never push there and never open PRs (the PR/`main`/realm
  process in the upstream section below does **not** apply). Work on `mod/big-hero-test`; when the
  owner asks to publish, fast-forward `main` to it (`git fetch . mod/big-hero-test:main`, no branch
  switch) and `git push fork main`. Only push when the owner asks.
- **Working hours.** The owner sometimes asks to pause game work (no test windows popping up); respect
  that until they say otherwise.
- **Never modify, extract-and-redistribute or publish WoW data.** The game reads Blizzard's MPQs at
  runtime from `..\Data`; that folder stays untouched. Don't claim the data; don't ship it.
- Keep changes in `crates/benilla-app/src/survivors/` (prefer new files) and mark them with a
  `Local mod:` comment. Touch engine crates only when needed (two so far, see below).
- The owner is new to game dev (data scientist / full-stack) and is exploring ideas collaboratively
  with AI: do not treat every request as rigid spec — fill in missing gameplay/UX details, fix
  rough edges proactively, and gently suggest improvements or push back when something will play
  better. Explain simply; show screenshots.

## Folder layout (`D:\Games\AzerothSurvivors\`)

| path | what |
|---|---|
| `AzerothSurvivors.exe` | Aethus's original build. **Not** built from this repo (different, older code). |
| `Data\` | WoW 1.12.1 MPQs, **trimmed** (only `patch*.MPQ`). Read-only for us. |
| `benilla-config\` | the original exe's settings. Don't write to it. |
| `azeroth-survivors-re\` | this repo (clone of github.com/OutThisLife/azeroth-survivors-re). |
| `azeroth-survivors-re\benilla-config\` | **our** build's settings (git-ignored), seeded from the original. |

## Build and run (Windows)

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo build --profile play -p warcraft-survivors              # the build we play and test (incremental)
cargo test  --profile play --lib -p benilla-app survivors::   # the mod's unit tests
```

**Stay on the `play` profile for everything.** Each Cargo profile keeps its own full set of
compiled files (`target\play\`, `target\debug\`, ...). `target\play\` is already built, so a
change to the mod recompiles only `benilla-app` and the launcher (about 1–5 minutes).

- **Never drop `--profile play`** (plain `cargo build`, `cargo test`, `cargo run`): that switches to
  the `dev` profile, whose `target\debug\` starts empty, so all ~600 crates compile from scratch.
  This repo builds dependencies at `opt-level = 3` even in `dev`, plus debug info, so that cold
  build takes as long as the first full build or longer (a 50+ minute run on 2026-11-26 was this).
- **Always pass `--lib` to `cargo test`**: without it Cargo also compiles 18 integration test
  programs (`auction_frame`, `mail_frame`, ...) that link the whole engine and contain no mod tests.
- **Don't touch `rustflags`, the linker, `Cargo.toml` profiles or the toolchain casually.** Any
  change there invalidates every compiled crate in every profile: the next build is a full one
  again (~15 min or more). On 2026-11-26 `.cargo/config.toml` gained
  `linker=rust-lld` (17:09) and that, plus the profile switch above, caused the rebuilds. It has
  since been rebuilt with that setting, so leave it as is unless it breaks linking.
- `cargo check` also uses the `dev` profile, and its first run walks every crate too. Prefer
  `cargo build --profile play`, which checks the code and gives you the exe at the same time.
- Builds are CPU-bound: close heavy apps (Docker/WSL, torrents) if they crawl. On 2026-11-26
  Windows Explorer was also using about 2.5 cores; restarting it in Task Manager helps.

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
- **The screenshot tour** (`WOW_SURVIVORS_TOUR=1`, or simply `.\tour-mod.ps1`) adds a picture of
  every screen and a staged fight; it is the fastest way to check UI work. Ask the owner first.
- A game window pops up on the owner's screen during a run. Ask before running if they may be in a
  meeting.
- `BENILLA_HOME=<dir>` points the build at another settings folder. **Always use one for auto-mode
  tests** (copy `benilla-config/` into a scratch folder, delete its `survivors-save-*.txt`, write
  `6 1 0 5` into its `survivors-pick.txt`): the game now autosaves per class, and an auto run
  without `BENILLA_HOME` would overwrite the owner's real character save.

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
- **Reading a zone's map**: `cargo run -q --profile play -p benilla-formats --example minimap_stitch --
  Azeroth <x0> <x1> <y0> <y1> out.png [points.txt]` stitches the client's minimap tiles (256 px per
  ADT tile) and can draw WoW-coordinate points on top (`wowX wowY r g b [size]` per line). Use it to
  trace roads, avoid lakes and rivers, and check a layout. Pixel to WoW for a picture starting at
  tile `(x0, y0)`: `wowY = (32 - x0 - px/256) * 533.333`, `wowX = (32 - y0 - py/256) * 533.333`.
  Never commit or share the pictures (Blizzard art).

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
10. **Hero & mobility collision** (`hero.rs`, `mobility.rs`): `drive_hero` moves a cached hero
    capsule (`HERO_COLLISION_RADIUS = 0.45`, height `CAPSULE_HEIGHT`) through the engine's
    `player::mover::grounded_step` / `airborne_step` (step-up, slopes, wall sliding, real landing
    on WMO floors/porches/props, jump arcs preserved past `ground_clamp_creatures`). Blink and
    Charge trace forward at chest height so they stop in front of walls/fences/trees.
11. **Monster collision & steering** (`enemies.rs`, `auto.rs`): moving enemies sweep a waist-high
    sphere with `WorldCollision::cast_body` (zero casts when idle), slide along walls, and pick a
    clear left/right steering angle via short `ray_body` probes when blocked head-on. `spawn_enemies`
    rejects spots inside solids or under roofs (`faces_near_body` + down-ray). Auto mode adds a
    detour turn if held up by a fence or rock.
12. **Camera collision** (`hero.rs` `place_camera`): `WorldCollision::cast_camera` snaps the boom
    in immediately before walls, roofs, rocks and tree trunks, and eases smoothly back out once clear.
13. **Zone layouts & custom props** (`layout.rs`, `units.rs`, `mod-layouts/elwynn_forest.txt`):
    editable per-zone layout files (`prop`, `hide`, `hide_id` in WoW offsets from zone centre, with
    Elwynn embedded as fallback and live disk override). Verified that `GameObject`s with M2
    collision meshes automatically get static colliders from `entities::attach`; `strip_pickup_colliders`
    removes colliders from loot drops (`GoldPilesmall01`, `Sack01`, `TreasureChest01`) so pickups
    never block movement.
14. **Engine hooks (`benilla-world`)**:
    - `crates/benilla-world/src/terrain_stream.rs`: optional `DoodadFilter` resource (`DoodadClearing`
      discs + `(map, unique_id)` set) checked before `register_doodad` so chosen existing doodads
      spawn neither meshes nor colliders (WoW data untouched).
    - `CanopyOccluders` (`terrain_stream.rs` + `terrain_stream/spawn/mod.rs`): records approximate
      crown cylinders for tall leafy trees so `place_camera` pulls in below overhanging leaves.
15. **Dev / Admin panel** (`admin.rs`, `F1`): modal 3-column dev panel while paused — Hero tools
    (`+1/+5 Level`, `+1/+5 Skill Pt`, `Full Heal`, `+250 Gold`, `God Mode`, `Teleport to Zone Center`),
    Monster tools (`Lv -5/-1/Reset/+1/+5` scaling live & future spawns' level/HP/damage, `Respawn Camps`,
    `Spawn Boss`, `Clear All`), World/Drops (`Drop Loot Pack`, live `Reload Layout`), plus a full
    **All Gear Items** catalog (5 rarities + every slot/base) and **Class Skills** catalog with tooltips.
16. **Menu zone filter & drop-rate tweak** (`menu.rs`, `items.rs`): menu lists only zones whose
    centre ADT exists in `Data` (the 6 loadable zones under trimmed data); `GEAR_CHANCE` / `SKILL_CHANCE`
    tuned to `8%` / `2.5%`.
17. **Visible live character gear & class starter outfits** (`wardrobe.rs`, `units.rs`, `hero.rs`,
    `items.rs`): hero spawns as `EntityKind::Player` (`ChrRaces.dbc` body models) with verified
    `ItemDisplayInfo` synthetic entries seeded into `crate::items::Items`. Every class starts fully
    dressed (Plate/Mail/Leather/Cloth + pants + weapons/shields), and equipping/unequipping Helm,
    Chest, Hands, Feet, or Weapon re-dresses the 3D character live in-place (`redress_player_looks`).
18. **ARPG Town Sanctuary + Single-Path Road Loop** (`town.rs`, `layout.rs`, `enemies.rs`, `hud.rs`,
    `mod-layouts/elwynn_forest.txt`): runs start in peaceful **Town Sanctuary** (Goldshire cobblestone
    square) with a glowing **Map Portal**, dressed **Quartermaster Merchant** (buy/sell/restock/gamble),
    and 36-slot **Stash Chest** (`[E]` to interact). Entering the portal teleports to the crafted
    single-path Elwynn road with roadside props, 4 curated packs, and an End Boss; slaying the Boss
    opens the **Exit Portal** to Tier N+1. Press **`T`** (or click **Recall Town**) anytime on the road
    to warp back to Town at full HP; dying offers **Respawn in Town** keeping gear, gold, and stash.

19. **Roads on real roads** (`mod-layouts/*.txt`): traced on the stitched minimap. Elwynn: Goldshire
    east along the real dirt road (no more Crystal Lake crossing) to the Redridge border. New
    **Westfall** (town at Sentinel Hill, road south and west to Moonbrook) and **Duskwood** (town at
    Darkshire, road west to Raven Hill), embedded in the exe via `include_str!` (a file on disk still
    overrides). Spawns reject water (`water_surface_at`) and search nearby for dry open ground.
20. **Richer loot** (`items.rs`): 10 special affixes with real combat effects (life leech, life on
    kill, thorns, dodge (a banked meter, no luck streaks), fortify, magic find, gold find, +N to all
    skill levels, +N projectiles, boss damage); Rare gear may roll one, Epic always, slot-gated for
    +skills / +projectiles. 18 named **uniques** (Thunderfury, Sulfuras, Band of Accuria, Rhok'delar
    with +2 projectiles but -10% power, Ring of the Gilded Hoard...; negatives are prices and do not
    scale with item level) at 1.2%
    of gear drops (15% for bosses), boosted by magic find. Effects live in `abilities.rs`
    (`cast_abilities`, `apply_hits`), `hero::hurt_hero` and `enemies.rs` (thorns, gold find).
21. **Build variety** (`gems.rs`, `items.rs`): 8 more trade-off support gems (Greater Multiple
    Projectiles, Concentrated Effect, Spell Echo, Brutality, Elemental Focus, Fork, Inspiration, Swift
    Affliction); gems drop from monsters (2%); a quarter of skill drops come from other classes.
22. **Forge and trainer** (`forge.rs`, `town.rs`): Smith Argus (`Phase::Forge`) rerolls, upgrades
    rarity (to Epic) or imbues a special into bag gear for gold (`items::Craft`, `items::craft`,
    `items::roll_mods`); Brother Sammuel refunds the whole passive tree for `20 x level` gold.
23. **Champion packs** (`enemies.rs`): elites and one pack in five roll an affix (Swift, Brutal,
    Armored, Giant, Frenzied: `CHAMPION_AFFIXES`), are bigger, give double XP and drop gear 4x as
    often with +50% magic find; a banner names them when they wake.
24. **Save / load** (`save.rs`): one plain-text save per class in the settings folder
    (`survivors-save-<class>.txt`), written every 15 s while playing and read when that class starts:
    level, XP, gold, tree, points, tier, gear, skills, sockets, bag and stash. Delete the file to start
    that class fresh.

25. **All six zones have real roads**: Gurubashi Arena (camp on Stranglethorn's north-east road,
    boss inside the arena), Fire Plume Ridge (camp south-east of the volcano, trail round its south
    side; kept off Kalimdor tile column 33, whose western neighbours are missing, which hung the
    loading screen), Gates of Ahn'Qiraj (camp on Silithus's northern track, south to the Gates).
26. **Fixes**: only the road's end boss (`Enemy::area_boss`) opens the exit portal (elite pack
    leaders used to, ending a road after one elite); the camera arm keeps a floor (4.5 yd for solids,
    9 yd for canopies) so jungles don't collapse the view into the hero.

27. **Loot labels and new character** (`items.rs` `loot_labels`, `hud.rs`, `save.rs`): Rare-and-up
    gear, uniques, skills and gems show a coloured name over the drop until picked up; the pause menu
    has **New character (erase save)**, which deletes the class's save and returns to the menu.

28. **Item comparison** (`hud.rs` bag tooltip): under "Worn now", one green/red line per stat that the
    bag item would raise or lower against the worn piece in that slot.

29. **Balance knobs** (`enemies.rs`, top of `spawn_enemy_ex`): `HP_BUMP` (4.0) and `DAMAGE_BUMP` (3.0)
    lift the old horde-tuned monster numbers for packs of 3-5; `HP_PER_HERO_LEVEL` (0.25) and
    `DMG_PER_HERO_LEVEL` (0.06) make monsters keep pace with the hero. Auto test after: a Mage clears
    ~40% slower than before; a Warrior's Whirlwind still one- or two-shots Elwynn packs and is never
    seriously hurt. Hero power (STR/AGI/INT, flat damage, amps) is the bigger lever; tune by playing.

30. **Boss mechanics** (`enemies.rs`): bosses and elite leaders wind up a Thunder Clap **slam**
    (1.1 s, standing still, `SLAM_*` constants) that hits for 2.5x their damage within 7 yd: step out
    to dodge it (area boss every 7 s with a banner, elites every 10 s). The road's area boss calls
    four champion adds once below half health. `WOW_SURVIVORS_BOSSTEST=1` makes auto mode call a boss
    beside the hero at 25 s; slams log `survivors: <name> slams (<d> yd, hit|dodged)`. Verified: a
    Warrior took a slam (329 -> 161 HP) and stepped out of the next.

31. **Three support sockets per skill** (`items::SUPPORT_SOCKETS`): inventory, casting
    (`gems::supports_apply` takes a slice), saves and the sheet's socket row all follow the constant.

32. **Keystones with trade-offs** (`tree::keystone_extras`): each of the nine keystones adds a bonus and
    a price on top of its own stat (Apex Assassin: +8% crit, -18% health; Windforce: speed and dodge,
    -10 armour; Arcane Supremacy: +1 to all skills, -12% health...). Tooltips show the price in red;
    `items::mod_text` prints negatives as "-12% Health". A test keeps every keystone covered.

33. **Crafting orbs** (`forge::ORB_NAMES`, `Run::orbs`, `GemKind::Orb`): Orbs of Reforging, Ascension
    and Imbuing drop from champions (6%) and bosses (always one), are picked up like gems (big purple
    wisp, banner), saved, and pay for the matching forge craft before gold. Verified: a Westfall run
    picked one up and the save holds `orbs 1 0 0`.

34. **Death costs gold** (`hud.rs`, RespawnTown): respawning in town drops 10% of the gold carried;
    gear, stash and orbs are kept (Diablo softcore).

35. **Map modifiers per tier** (`enemies::TIER_MODS`, `tier_mods`, `tier_effect`): tier 1 is plain;
    tier 2 rolls one modifier and one more every three tiers (max 3), picked from the tier number:
    Swift, Brutal, Hardy, Swarming (+2 per pack), Rich, Savage. Each raises monster health, damage,
    speed or pack size and adds magic find to drops; the road HUD shows them after the tier
    ("Elwynn Forest T5 (Swarming, Swift)"). Seen in game with `WOW_SURVIVORS_TIER=5` (auto mode
    starts the road at that tier); tier 5 was visibly harder (slower kills, the Mage took damage).

36. **Foe labels** (`enemies::foe_labels`): champions show "<Affix> <name>" in blue and bosses/elite
    leaders their name in orange over their heads, on a dark backing; gone when they die. Verified
    on Westfall's boss.

37. **More uniques** (`items::UNIQUES`, 18): see item 20; negative values are prices, shown in red
    in tooltips and never scaled by item level.
38. **Skills rank up through use** (`Run::skill_xp`, `Run::grant_skill_xp`, `items::SKILL_XP_PER_RANK`):
    every slotted skill banks the hero's XP and ranks up at 120 x rank (banner); saved per skill key.
    The skill tooltip shows "Rank progress: a / b XP". Unit-tested; not yet watched in game.

39. **23 support gems and a rotating shelf** (`gems.rs`): five more (Vicious Projectiles, Melee Splash,
    Ruthless, Arcane Surge, Assassin's Mark); Arcanist Lyra now stocks ten that change with the road
    tier (`gems::vendor_stock`), the rest drop. A test checks every gem supports some skill. The
    vendor screen with the new shelf was not looked at in game.

40. **Manual combat** (`combat.rs`, VISION 8.1): skills fire on `1 2 3 4 Q R` (hold to repeat)
    instead of by themselves; `Tab` cycles enemies nearest first, a left-click selects one (the
    gold "Target:" label), `Z` toggles the old auto-cast. Aimed skills hit the selected target
    when it is in reach, else the nearest; a press with nothing in reach costs nothing and flashes
    the hotbar slot red. The camera orbits with the right mouse button only; the character sheet
    is `I` only. Auto mode turns auto-cast on.
41. **Trigger gems and 10 new supports** (`gems.rs`, VISION 8.2): Cast on Kill / Critical Strike /
    Damage Taken / Boss Hit fire their skill on the event (internal cooldowns 0.6/0.4/1.0/1.5 s;
    first trigger socketed wins; hotbar shows `Kill`/`Crit`/`Hurt`/`Boss`), plus Overcharge,
    Culling Strike, Life Gain on Hit, Minefield, Controlled Destruction, Faster Projectiles: 33 gems.
    Events go through `Run::trigger_events`, consumed each frame by `cast_abilities`.
42. **Continuous density** (`enemies::plan_groups`, VISION 8.3): groups every 8-14 yd across the road
    (±9 yd), 4-8 strong, every 6th a blob of 10-14 frail monsters, every 15th elite, breathers
    after every 12. Balance after this is untested in game.

43. **Return where you left** (`town.rs`, VISION 8.6): recall and death store `Run::return_point`;
    the Map Portal takes the hero back there once (groups stay cleared). Not saved across sessions.
44. **Passive tree 2.0, first half** (`tree.rs`, VISION 8.10): overlap relaxation with a test, 1800 px
    canvas, 512-bit mask (`TREE_WORDS`), 21 PoE-style cluster wheels appended (181 -> 349 nodes).

48. **Zone map** (`worldmap.rs`, VISION 8.7): `M` shows the zone's minimap tiles stitched in memory
    with the road, town, groups (red/grey), boss, return point and hero; wheel zoom, drag pan.

45. **Waypoints** (`waypoint.rs`, VISION 8.5): `E` at the Map Portal opens `Phase::Waypoint`: this
    zone's road (or the return point, or the next tier) and travel to every zone that loads.
    Travelling sets `Selection::stage`, clears the road and keeps the tier. Not seen in game yet.
46. **Shop 2.0** (`town.rs`, VISION 8.9): restock on every town arrival (`Run::town_visits`), wares at
    max(tier, hero level), a guaranteed Rare, a featured Epic at 2x, buyback of the last 6 sales,
    gamble by slot (2% unique), "Sell Junk" for white and green gear.
47. **Items 2.0, first half** (`items::roll_affixes`, VISION 8.8): up to 3 prefixes and 3 suffixes,
    tiers T1-T5 gated by item level, `Item::tiers` saved as a 9th field, tooltips show "T2 prefix".

49. **Real towns** (`town_scene::TownStyle`, `layout.rs`, VISION 8.4): `town_style real` and
    `service <name> dx dy` layout lines. Elwynn's hub is now Goldshire's crossroads; Sentinel Hill
    and Darkshire drop the camp props. NPC spots were read off the minimap, not seen in game.

50. **Potion belt** (`potions.rs`, VISION 8.11): five potions on Shift+1..5 with charges from kills,
    full in town; effects feed `Run::stats`. Belt bottom-left with charge bars and tooltips.

51. **Second batch, unit-tested, exe not rebuilt yet** (see CONTINUE.md): tree to ~670 nodes with stat
    highlight and three masteries, Augment/Annul at the forge, loot filter (`L`, hold `Alt`), the
    atlas (stars and zone unlocks) and per-base implicits.

52. **Road events** (`road_events.rs`, VISION 8.14-8.17): shrines (walk over: Fury, Haste, Titans,
    Fortune, Renewal), Rampage kill streaks (bonus XP from 10 kills), strongboxes (`E`: two waves,
    then boss loot), and the road boss's Rain of Fire pools, charge and enrage.
53. **One town and a Map Device** (`waypoint.rs`, `town.rs`, VISION 8.18; owner's call 2026-12-01):
    Goldshire is the only town. The portal lists the six zones as maps (tiers 1-6 in WoW level
    order) in three cycles (Normal, Nightmare, Hell: tiers 7-12, 13-18); maps open one by one.
    Recall/death/exit outside Elwynn load Goldshire (`Run::go_home`); other zones have no town.
    The per-zone `town_style real` lines in Westfall/Duskwood layouts are now unused.

54. **Map scaling** (`items::drop_ilvl`, `enemies::map_clock`, `enemies::map_effect`): drops gain +2 item
    levels per tier (bosses +3); the old minutes-played scaling now follows the tier; corrupted maps
    (device toggle) add a modifier for +30% magic find.

55. **Economy and progression pass** (`balance.rs`, VISION ch. 10; owner's playtest 2026-12-02):
    area level per tier and a PoE over-level XP penalty; steeper XP curve (`30 x l^1.5 + 20`);
    skill gems rank every 600 x rank XP, duplicates are half a rank of study; density ramps in over
    tiers 1-6; monsters follow the tier only (no hero-level catch-up), sturdier base (HP x7, damage
    x4); drops cut (gear 3.5%, skills 1%, gems 0.8%), gold 30% of kills with small tier-scaled piles,
    item sell value `base x (1 + 0.15 x ilvl)`. A model test walks a road and checks the per-map
    targets (Elwynn T1 clear: ~250 monsters, level 1 -> 6, ~9 gear, ~290 gold).

56. **Boss twists** (`boss_twists.rs`, VISION 9.1): each map's road boss has a signature mechanic on
    top of slam/fire/charge: Pack Leader adds (Elwynn), bombs (Westfall), Night Terror mend
    (Duskwood), Venom cleansed by a Healing Potion (Stranglethorn), Eruption's wide long pools (Fire
    Plume), Burrow (Silithus). Nightmare doubles waves, Hell shortens telegraphs, Torment adds the
    next map's twist. `ActiveTwists` is read by `spawn_enemies` and `burning_ground`. Unit-tested;
    not yet seen in a window.
57. **Area level on the HUD** (`balance::level_note`): the road header shows "Area lv N" and the XP
    cut when the hero out-levels the map; Map Device rows show each map's area level.
58. **Crafting bench** (`items::RECIPES`/`bench_*`, `forge.rs` third column, VISION 9.4): six exact
    affixes taught by each map's first clear, gold only, one per item (tier 9 = crafted), removable
    for free.
59. **Gem quality** (`gems::quality_bonus`, VISION 9.2): supports drop with 0-10% quality (0.5% more
    damage per 1%), polished +5% at the forge for gold up to 20%; saved per socket.
60. **Death XP and auto-salvage** (`balance::death_xp_loss`, `items::auto_salvage`): respawning costs
    5-25% of the level's XP by cycle (never a level); spare gear the loot filter hides is salvaged
    into gold on pickup instead of filling the bag.
61. **Starter AoE and skill tomes** (`balance::starter_aoe`, `town::tome_stock`): new heroes start with
    a pack-clearing second skill on key 2; Arcanist Lyra sells up to four unowned class skills
    as tomes for gold. Neither seen in a window yet.
62. **Champion affixes Volatile/Vampiric** (`enemies::VOLATILE`, `VAMPIRIC`): death bursts and
    life-on-hit packs. 63. **Map objectives** (`objectives.rs`, VISION 11.1): one optional goal per
    opened map, shown under the road header, paid in orbs and gold. Both unit-tested only.
64. **Collection** (`collection.rs`, VISION 11.4, key `U`): a shared log of uniques found, per-map
    signature sets worth +1% magic find each, in `survivors-collection.txt`.
65. **Pinnacle** (VISION 11.2): Pinnacle Keys from Hell+ Silithus bosses open a pack-free Gurubashi
    Arena at tier 24 whose boss runs all six twists by life phase; two signature uniques drop.
66. **Tree fourth growth** (`tree.rs`, VISION 8.10): rings 6-7 per wing, hybrid rings 4-5, three apex
    keystones; ~1,500 nodes, `TREE_WORDS = 32`, canvas 4,900 px. Not looked at in a window.
67. **Objective preview and recent finds** (`objectives::preview`, `Run::recent`): Map Device rows name
    each map's objective and reward before travel (fixed until the next town visit); the `U` card
    lists the last eight notable pickups with map and tier. Torment maps add a second, different
    objective (`objectives::preview_second`, `Run::objective2`). The Pinnacle times its phases
    (`boss_twists::note_phase`); the fastest picks the first signature drop's map. Collection finds
    carry the date (`collection::today`). Unit-tested only.
68. **Tier sets** (`sets.rs`, VISION 12.1): nine four-piece class sets (WoW tier 1 names) on Head,
    Chest, Hands, Feet; (2) and (4) bonuses in `Run::stats`; 1.5% of gear drops (12% bosses), three
    in four your class, smart loot favours missing pieces; tooltip set block; `U` card counts pieces;
    F1 **+Class Set**. Smith Argus **transmutes** two off-class pieces into a missing own piece
    (VISION 12.2). Unit-tested only.
69. **Tree untangled** (`tree::route_through`, `tree::untangle`): no link is drawn across a node and
    no two links cross (both unit-tested; `dump_tree_layout` is an ignored test that writes the
    layout for offline drawing with `SURVIVORS_TREE_DUMP=<file>`).
70. **Play my route** (`worldmap::play_route`, VISION 8.7): Enter on the `M` map makes the drawn route
    the zone's road for the session (boss at its end), Delete restores the zone's own road.
71. **Feel pass** (VISION ch. 13, an expert review): monster health bars with a trailing chip
    (`foebars.rs`), banners on a dark backing with a trail of overwritten ones, and a red danger
    vignette below 35% health plus a flash on hits of 12%+ (`feel.rs`). Unit-tested; not seen in
    a window yet.
72. **First-time tips** (`tips.rs`, VISION 13.5): 13 one-line tips (town, road keys, points, potion,
    gem, compare, orb, unique, set, device, forge, map, death), each shown once for 9 s above the
    hotbar, never during the road boss fight; remembered for every class in `survivors-tips.txt`.
73. **Screenshot tour** (`auto.rs` `TOUR_TOWN`/`TOUR_ROAD`, `tour-mod.ps1`, VISION 13.6):
    `WOW_SURVIVORS_TOUR=1` with auto mode photographs every screen and a staged fight (bars, low
    health, banner trail, zone map, boss slam), one picture per step, "tour done" in the log.
    `.\tour-mod.ps1` runs it in a throwaway settings copy (~4 min window). Built, not run yet.
74. **Loot beams** (`beams.rs`, VISION 13.7): light columns over uniques (orange) and set pieces
    (green, 9 yd), Epics (purple, 6.5 yd), skill books (cyan) and Rares with a T1 affix (white,
    3.5 yd); they rise as the item lands, breathe, and go when it flies to the hero. The minimap
    shows the same drops as diamonds, pinned to its rim when out of view. Not seen in a window yet.
75. **Header plate** (`hud.rs` `HeaderParts`/`HeaderPart`, VISION 13.8): the top-centre header sits on
    a dark gold-edged plate; zone and tier big, then modifiers (orange), status (area level, packs,
    boss distance; green once the boss dies) and the objective in smaller lines, `·` not `|`.
76. **Impact** (`feel::impact`, VISION 13.9): trauma-model camera shake on hits of 12%+ health,
    slams landing within 14 yd, and leaders dying; the road boss's death adds a 0.8 s slow-motion
    kill moment (`Time<Virtual>` relative speed, on real time). `SHAKE_SCALE = 0` turns shake off.
77. **Map Device as an atlas** (`waypoint.rs`, VISION 13.10): a compact map list (star pips, state
    word, gold edge on the focused one) beside a detail card for the hovered map: modifier chips,
    area level / item level / stars blocks, boss twists, the three treasure uniques with icons
    (found ones lit), objectives with rewards. Opens focused on the next map to clear.
78. **Loot fountain** (`items::LootArc`, `fly_loot`, VISION 13.11): drops arc out of the corpse
    (higher for Epic and unique), spinning, onto two rings of landing slots so a boss's burst never
    piles up; no pickup, label or beam until they land.
79. **Options** (`options.rs`, VISION 13.12): an Options card on the pause screen: Camera Far /
    Mid / Close (30/26/22 yd, 61/58/55 degrees), Screen shake Full / Low / Off, Tips On / Off,
    Loot beams On / Off; saved in `survivors-options.txt`, shared by every class.

## Known issues / not verified

- Clicking in the character screen and Dev/Admin panel by hand was **not** tested by a human yet.
- Loot labels are verified: auto mode drops a unique and an Epic in town out of pickup range and
  saves `loot.png`.
- Some humanoid enemies (Defias) look naked: the engine already composites NPC armour
  (`entities/attach/mod.rs` passes `worn.bodyslots` into `skin_key` for units too), but the armour
  texture components themselves are missing from the trimmed data, so nothing can be painted.
- Item 55 retuned the economy from the owner's playtest; tune `balance.rs` and the knobs it names by playing.
- The auto-player walks the road pack by pack, gives up on a pack after 6 s without a kill and
  wiggles free. Stranglethorn's road was retraced at 2x zoom (the first trace ran 10-60 yd east of
  the real road) and ferns and fallen roots within 16 yd of it are hidden (`hide ... fern|root`), which
  removed the fern-and-log pockets that trapped the hero. Use the same trick on other jungle roads.
- `data::VICTORY_SECS` no longer times anything: `enemies::map_clock` maps tiers 1-18 onto its curves.

## Next steps

**Start with [`CONTINUE.md`](CONTINUE.md)**: an unbuilt WIP batch (bigger tree, Augment/Annul,
loot filter, atlas) waits on the branch, plus the designed-but-unbuilt list.

0. **Playtest checklist for the 2026-11-28/29 batch** (built and unit-tested, none of it seen in a
   window yet, because the owner was gaming):
   - Goldshire hub (items 49): does any NPC or the portal stand inside a wall? Fix with the
     `service <name> dx dy` lines in `mod-layouts/elwynn_forest.txt`, no rebuild needed.
   - Manual combat (40): hold `1`, Tab through a pack, click a monster, `Z`; the gold "Target:"
     label and the red flash when nothing is in reach.
   - Trigger gems (41): socket Cast on Kill with Frost Nova and watch it fire on kills.
   - Density (42): frame rate with a blob of 14 awake; does the road feel full but not a wall?
   - `E` at the portal (45): the Waypoints screen; travel to Westfall mid-run (loading screen).
   - Recall with `T`, then the portal's "Return to where you left" (43).
   - `M` (48): the zone map; groups turning grey as they die.
   - Shop (46), affix tiers in tooltips (47), potions on Shift+1..5 (50), the bigger tree (44).
1. **Playtest** the new loot, forge, champion packs and saves by hand (the auto player never clicks).
2. **Zone polish**: the six roads are traced; each zone could get its own town dressing (today every
   zone reuses the Northshire layout from `town_scene.rs`) and themed packs along the road.
3. **Balance**: early monsters are too weak for a ranged hero; tune the champion share and affix
   numbers.

---

> **Below: the upstream fork's original guide.** Its code map, commands and invariants are
> useful; its shipping process (PRs, `main`, the realm) does not apply to this local mod.

# Working in this repository

wenilla is a fork of [samwhosung/benilla](https://github.com/samwhosung/benilla), a from-scratch
WoW 1.12.1 client in Rust + Bevy, that adds a browser build and a realm service to host it. The
fork rides on upstream: upstream is merged into `main` as it publishes, and our own work lives
on the same branch alongside it. This file is the map for a person or an agent who has to build,
fix or ship something here. The path from a merge to a running realm is documented in
[wenilla-realm/docs/RELEASE.md](https://github.com/Arnesen/wenilla-realm/blob/main/docs/RELEASE.md);
syncing upstream is [docs/UPSTREAM.md](docs/UPSTREAM.md). Upstream's own map and rules for the
client crates are `docs/METHOD.md`, `docs/MAP.md` and `docs/CONTRIBUTING.md`; read them before
changing client code, and treat this file as authoritative for the fork's crates and process.

## What lives where

| path | what | whose |
|---|---|---|
| `crates/benilla-*` | the client: formats, world, UI, protocol, app | upstream's, plus our `#[cfg]`-gated carries |
| `crates/benilla-app/src/webbridge/` | the JavaScript bridge, wasm side | ours |
| `crates/wenilla` | the wasm entry crate (`#[wasm_bindgen(start)]`) | ours |
| `crates/wenilla-host` | local dev server: static files, `/data/*`, `/ws/*` relay. Loopback only. | ours |
| `crates/wenilla-realm` | the realm service: login, play page, admin panel, relay. This runs in prod. | ours |
| `crates/wenilla-realm/templates/play.html` | the realm's player page (Askama, compiled into the binary) | ours |
| `web/` | the page side: `index.html` (dev page), `boot.js`, `platform.js`, `bridge.js`, `examples/`, `wasi_stubs.js` | ours |
| `scripts/web-setup.sh`, `scripts/web-build.sh` | toolchain and build for the wasm | ours |
| `third_party/mlua-sys` | Lua 5.1's C build for wasm | ours (vendored) |
| `.github/workflows/check.yml` | the PR gate: wasm check + realm tests | ours |
| `.github/workflows/bump-realm-pin.yml` | tells wenilla-realm about every new `main` head | ours |

## Commands

```bash
scripts/web-setup.sh        # once per machine: wasm target, wasm-bindgen-cli at Cargo.lock's exact version, wasi-sdk, binaryen. No sudo.
scripts/web-build.sh        # → web/dist (WebGPU build). WEB_DEBUG=1 keeps symbols for readable stack traces.
cargo run --release -p wenilla-host -- --www web/dist --data /path/to/WoW/Data --upstream 127.0.0.1
                            # http://127.0.0.1:8090/ — needs a realmd:3724 and mangosd:8085 at --upstream
cargo check --target wasm32-unknown-unknown -p wenilla --no-default-features --features webgpu
                            # the wasm build without linking; what check.yml runs
cargo check --workspace --all-targets      # native (Debian/Ubuntu: libasound2-dev libudev-dev)
cargo test -p wenilla-realm                # the realm service end to end, mock SOAP, sqlite; no game data needed
cargo test --workspace                     # ~320 tests need a 1.12.1 patch chain and fail without one, on pristine upstream too
```

A browser for testing needs WebGPU; the world does not run without it. Linux Chrome needs
`--enable-unsafe-webgpu`. Without an adapter the client aborts in
`wgpu::create_bind_group_layout` at world entry: that is the missing adapter, not your change.
A throwaway profile with a devtools port, for driving it from a script:

```bash
google-chrome --user-data-dir=/tmp/wenilla-chrome --enable-unsafe-webgpu --remote-debugging-port=9333 http://127.0.0.1:8090/
```

## Invariants

- **Carries are `#[cfg]`-gated or in our own files.** A change inside an upstream file goes
  under `#[cfg(target_arch = "wasm32")]` or `cfg(not(target_os = "macos"))`, or into a new
  file. The next upstream merge conflicts on every upstream line a carry touches, so touch few.
- **Upstream is merged, never copied.** A sync is a real merge commit with `upstream/main` as
  its second parent. A single-parent content copy loses the ancestry and re-raises every
  conflict at the next sync. See docs/UPSTREAM.md.
- **`main`'s head is what prod builds.** A push to `main` makes the pin bot write the sha into
  wenilla-realm's `upstreams.env`, and its CI builds the images. Do not merge to `main` what you
  would not ship. `main` accepts PRs only and cannot be force-pushed (repository ruleset).
- **Never press GitHub's "Sync fork" button.** On a diverged fork its "discard commits" path
  hard-resets `main`. Sync through a PR.
- **What ships is the `cp` line in `scripts/web-build.sh`.** A page-side file that is not on it
  never reaches `web/dist`, so never reaches the realm image. `play.html` imports page modules
  dynamically and never load-bearing, so a missing file is a console warning, not a black canvas.
- **Two pages, not one.** `web/index.html` is the dev page (`wenilla-host`); the realm's players
  see `crates/wenilla-realm/templates/play.html`. A page feature exists only where it was added.
- **`wasm-bindgen` crate and CLI versions must match exactly**; `web-setup.sh` enforces it.
- **No threads, no std time on wasm.** `std::time::Instant`, `SystemTime` and `env::vars_os`
  panic there; use `bevy::platform::time::Instant` or `web-time`. Upstream has no CI and never
  builds the wasm target, so a wasm-only break in an upstream change is caught only by
  `check.yml` or your own `cargo check --target wasm32…`.
- **`ring_reaction` returns 0..7**; every consumer adds `+ 1` for the Lua 1..8 scale.
- **Askama templates compile at build time.** A broken `play.html` fails `cargo build -p wenilla-realm`.
- **`gh pr create` needs `-R Arnesen/wenilla`.** Without it `gh` targets the fork's parent,
  where pull requests are closed.

## How a change ships

1. Branch from `main`, open the PR against `Arnesen/wenilla`. `check.yml` runs the wasm check
   and the realm tests.
2. Merge. Squash is fine for ordinary work; a sync PR must be merged with a merge commit.
3. Within a minute the pin bot commits `WENILLA_COMMIT=<sha>` to wenilla-realm. About 25
   minutes later `ghcr.io/arnesen/wenilla-realm:latest` is the new build and the smoke job has
   booted it.
4. The operator runs `./realmctl update` on the VM. Nothing deploys itself.

## Where to look when

| symptom | look at |
|---|---|
| the wasm panics at boot with `RuntimeError: unreachable` | rebuild with `WEB_DEBUG=1`; check for a WebGPU adapter first; `?bridge=0` rules the bridge out |
| a page feature works on the dev page and not on the realm | the `cp` line in `web-build.sh`, then `play.html` vs `index.html` |
| wasm-bindgen glue errors at load | version drift: rerun `scripts/web-setup.sh` |
| an upstream merge broke only the wasm build | `cargo check --target wasm32…`; the `cvars.rs` struct-vs-tuple case is the pattern |
| no sound in the browser | both pages resume the AudioContext on the first gesture; the per-target mixer backend is our carry in `sound/mixer.rs` |
| the world freezes ~200 ms at zone lines | the soundscape carry (`sound/zone.rs`, `sound/web_load.rs`), wasm-only |
| short stalls in the browser on the first play of a sound (combat, a new creature, footsteps on new ground) | the SFX carry (`sound/kit/deferred.rs`, the glue and cinematic arms of `sound/glue.rs`/`sound/cinematic.rs`), wasm-only |
| the prod image is not what `main` says | wenilla-realm/docs/RELEASE.md, "When it breaks" |
