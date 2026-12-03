# Azeroth Survivors — ARPG Vision & Design Bible

> **Audience**: Project owner + AI contributors (`AGENTS.md`). This document captures the creative direction, core mechanics, progression systems, and roadmap so every session builds toward one cohesive Path of Exile / Diablo-inspired Azeroth ARPG.

---

## 1. High-Level Direction

*Azeroth Survivors* is transitioning from a short arena-survivor prototype into a **structured, single-path ARPG campaign & endgame loop** set inside real World of Warcraft zones:

- **Hub-and-Route Flow**: A calm, strictly safe **Town Sanctuary** (no enemies, no XP clutter) connected by portals to long, handcrafted **Single-Path Combat Roads** lined with 60–80 monster packs, periodic elites, roadside props, and an end-of-road **Area Boss** guarding the exit portal to the next tier/location.
- **Tactile Combat & Buildcraft**: PoE/Diablo-style itemization (primary attributes, weapon/spell scaling, attack reach, elemental/school amplifiers, double-hit chance, rarity-driven secondary mods), **Support Gems** socketed into active skills, and a large multi-sector **Passive Skill Tree** (180+ nodes) separate from Inventory & Character Sheet.
- **Visual Identity**: Heroes wear real WoW equipment models both in the world (`EntityKind::Player`) and in a rotating **3D Paperdoll** inside the Inventory window (`I` / `Tab`).

---

## 2. Core Loop

```
[Title Screen]
     │  Pick Class / Hero / Zone
     ▼
[Northshire Sanctuary (Town)] ◄─── [T] Recall Portal (from anywhere on the road)
  • Safe zone: 0 monsters, cleared trees/rocks
  • Map Portal ──────────────────► [Combat Road (e.g. Elwynn Highway)]
  • Quartermaster Marcus (Gear / Gamble / Sell)       • 60–80 curated packs along a long winding path
  • Arcanist Lyra (Support Gem Vendor)                • Streaming pack spawns (within ~85 yd)
  • Stash Chest (36 persistent slots)                 • Elites every ~15 packs + End Boss + Exit Portal
```

1. **Prepare in Town**: Buy/gamble gear from Marcus, purchase Support Gems from Arcanist Lyra, arrange gear, stats, and skill sockets in the 3D Paperdoll Inventory (`I`), allocate points in the Skill Tree (`P` / `K`), or stash items.
2. **Enter the Combat Road**: Step through the glowing Map Portal (`F`) to spawn at the western trailhead of the zone's highway (Tier `N`).
3. **Push the Highway**: Fight through 60–80 streamed packs along one continuous winding road toward the eastern Boss Arena, guided by a live HUD progress counter and compass (`Packs: X / 68 | Boss: N yd Dir`).
4. **Boss & Progression**: Slaying the road boss opens the Exit Portal to advance to Tier `N+1` (higher monster level, tighter elite density, better rarity odds). Press `T` at any time (with a short safety/town toggle) to Recall back to Northshire Sanctuary.

---

## 3. World Architecture

### 3.1 Separate Town Sanctuary (`Northshire Sanctuary`)
- **Location**: Northshire Abbey courtyard (`Azeroth_32_48`, WoW `[-8921.0, -135.0, 82.0]`) — geographically isolated from Elwynn's southern combat highway so town never overlaps or leaks combat packs.
- **Services**:
  - **Map Portal**: Sends the hero directly to the start of the selected zone's combat highway.
  - **Quartermaster Marcus**: Class-biased & level-scaled Weapons, Armor, Rings, and mystery Gambles; also buys unneeded bag items for gold.
  - **Arcanist Lyra (Support Gem Vendor)**: Sells PoE-style Support Gems that augment compatible active skills.
  - **Stash Chest**: 36-slot persistent storage shared while playing.

### 3.2 Long Single-Path Combat Roads (60–80 Packs)
- **Elwynn Highway (Map 0)**: Spans ~1,420 yards eastward across `Azeroth_31_49 -> 32_49 -> 33_49 -> 34_49` from the western Abbey crossroads past Goldshire outskirts, river/bridge crossings, and forest camps to the Eastvale Logging Camp clearing.
- **Streaming Activation**: Because WoW terrain/colliders load around the player, packs materialize dynamically as the hero comes within ~85 yd (`RoadPack` state tracks unspawned / active / cleared), keeping frame rate smooth and collision solid across kilometer-scale routes.
- **Pacing**:
  - ~68 packs total (`road_packs`), spaced ~18–22 yd along the highway waypoints.
  - **Champion / Elite Leaders** every ~15 packs with bonus XP and guaranteed Uncommon+ drops.
  - **Area Boss** at the final waypoint guarding the **Next Area / Next Tier Portal**.

---

## 4. Attributes, Combat Stats & Item Scaling

### 4.1 Primary Attributes
| Stat | Per-Point Effects | Primary Archetypes |
|---|---|---|
| **Strength (`STR`)** | `+4 Max HP`, `+2% Melee/Physical Damage`, `+1.2% Armor`, `+0.5% Area/Cleave` | Warrior, Paladin, Death Knight |
| **Agility (`AGI`)** | `+1.5% Attack/Cast Haste`, `+0.6% Crit Chance`, `+1.0% Move Speed`, `+1.5% Phys/Ranged Damage` | Hunter, Rogue |
| **Intelligence (`INT`)** | `+2.5% Spell Amplifier`, `+1.5% Elemental/School Damage`, `+0.8% XP Growth`, `+0.5% Regen` | Mage, Warlock, Priest, Shaman, Druid |

### 4.2 Expanded Combat & Elemental Stats
- **Base & Utility**: `Damage` (flat weapon/spell power), `MaxHp`, `Armor`, `Speed`, `Regen`, `Magnet`, `Growth`.
- **Scaling & Multipliers**: `Haste` (attack/cast speed), `Crit` (crit chance %), `CritMult` (bonus crit damage %), `Reach` (melee range & projectile travel reach), `Area` (AoE radius), `DoubleHit` (chance for an extra strike / attack per trigger).
- **Skill Amplifiers**: `SpellAmp` (global mage/spell power), plus elemental/school amplifiers: `PhysAmp`, `FireAmp`, `FrostAmp`, `ShadowAmp`, `HolyAmp`, `NatureAmp`.

### 4.3 Temporary Item Scaling Formula *(marked `// TEMPORARY SCALING:` in code)*
Until endgame crafting, affixes, and item bases are finalized, loot uses a clear, intentionally temporary rule:
- **Primary / Power Stats** (`Damage`, `Strength`, `Agility`, `Intelligence`, `MaxHp`, `Armor`, `SpellAmp`, `PhysAmp`, elemental amps) **scale with BOTH `item_level` AND `Rarity`**:
  - `scale = (1.0 + 0.14 * (item_level - 1)) * rarity_mult`
- **Secondary Mechanics** (`Haste` / attack speed, `Crit` chance, `CritMult`, `Reach`, `Speed`) **scale with `Rarity` ONLY (NOT `item_level`)**, keeping rare low-level finds exciting for speed/crit breakpoints without hyper-inflating to 100% crit at level 50.
- **Random Extra Amplifiers**: Uncommon+ items roll extra random amplifiers (e.g., `+X% Double Strike / Extra Attack Chance`, `+X% Fire/Frost/Shadow/Holy/Nature/Physical Damage`, `+X% Crit Multiplier`, `+X% Spell Amplifier`).

---

## 5. Inventory, 3D Paperdoll & Support Gems

### 5.1 Separate Aesthetic Inventory (`I` / `Tab`)
- Dedicated overlay separate from the Passive Skill Tree.
- **Centered Live 3D Paperdoll**: Uses the live `DressUpPreview` renderer so the hero turns smoothly (with `< / >` rotation controls) wearing their real currently equipped 3D weapon, helm, chest, hands, and boots.
- **Paperdoll Flanking**:
  - **Left Column**: `Head`, `Chest`, `Hands`
  - **Center**: Live 3D Character Portrait + Class/Level header
  - **Right Column**: `Weapon`, `Feet`, `Ring`
- **Compact Combat Summary**: Displays `STR / AGI / INT`, `Damage`, `Haste`, `Crit / CritMult`, `Reach`, `SpellAmp`, `DoubleHit`, and active Elemental Amps cleanly alongside gear.
- **24-Slot Bag + Stash Integration**: Click to equip/socket, right-click to sell in vendor windows or move to stash.

### 5.2 PoE-Style Support Gems & Arcanist Lyra
- Each of the **6 Active Skill Slots** carries **3 Support Gem Sockets** (`items::SUPPORT_SOCKETS`).
- Skills expose **Skill Tags** (`Melee`, `Projectile`, `Spell`, `AoE`, `Channeled`, `Movement`) and a **Damage School** (`Physical`, `Fire`, `Frost`, `Shadow`, `Holy`, `Nature`).
- **Support Gems** only activate when linked to a skill matching their required tags:
  1. **Multistrike Support** *(Melee)*: `+35% Extra Strike Chance`, `+18% Attack Speed`, `-12% Hit Damage` (two rapid swings).
  2. **Multiple Projectiles Support** *(Projectile)*: `+3 Projectiles` in a fan spread, `-15% Hit Damage` (great for Arcane Bolts, Frostbolt, Multi-Shot, Fel/Shadow Bolts).
  3. **Increased Area Support** *(AoE / Melee / Spell)*: `+38% Area / Cleave Radius`.
  4. **Faster Casting Support** *(Spell / Channeled)*: `+24% Cast Speed`.
  5. **Empower Support** *(Any Active)*: `+28% Total Skill Damage`.
  6. **Increased Crit Strikes Support** *(Any Active)*: `+14% Crit Chance`, `+25% Crit Multiplier`.
  7. **Chain Support** *(Projectile)*: `+1 Chain` (pierces/bounces onto an extra target).
  8. **Life Leech Support** *(Any Active)*: Heals `2.5%` of Max HP on skill hit (capped per trigger).
  9. **Ignite Support** *(Spell / Melee / Projectile)*: `+25% Fire Amplifier`, bonus fire burn tick.
  10. **Frostbite Support** *(Spell / Melee / Projectile)*: `+25% Frost Amplifier`, heavy chill slow on hit.
- **Socket Workflow**: Buy a gem from **Arcanist Lyra** -> gem enters your Bag -> select the target Active Skill slot in Inventory (`I`) -> click the gem in your Bag to socket it into one of the 2 linked sockets (or click a filled socket to return the gem to your Bag).

---

## 6. Massive Passive Skill Tree (`P` / `K`)

- **Separate Pan-and-Zoom Screen** (`Phase::SkillTree`, `1600×1600` interactive graph, mouse drag to pan, scroll wheel to zoom, click reachable nodes to allocate).
- **~180+ Interconnected Nodes** stored in a 256-bit bitset (`[u64; 4]`):
  - **Center Origin**: Class starting hub.
  - **North-West Sector (Red — Strength / Juggernaut)**: Max HP, Armor, Strength, Melee Damage, Reach, Cleave Area, Juggernaut Keystone.
  - **North-East Sector (Green — Agility / Deadeye)**: Agility, Attack Speed, Crit Chance, Crit Multiplier, Move Speed, Double Strike, Windrunner Keystone.
  - **South Sector (Blue — Intelligence / Archmage)**: Intelligence, Spell Amplifier, Fire/Frost/Shadow/Holy/Nature Amps, XP Growth, Regen, Archmage Keystone.
  - **Outer Ring Bridges & Clusters**: Hybrid highways linking sectors (`STR+AGI` Slayer, `AGI+INT` Spellblade, `STR+INT` Templar), Notables, and Keystones.

---

## 7. Multi-Phase Roadmap

- **Phase 1 (Current Target)**:
  - `VISION.md` + `AGENTS.md` integration.
  - Separate **Northshire Sanctuary** town (`32_48`) + **Arcanist Lyra** Gem Vendor.
  - **68-Pack Elwynn Highway** across `31_49 -> 34_49` with streaming spawns & HUD boss compass.
  - **STR / AGI / INT**, expanded combat/elemental stats, & clearly commented `// TEMPORARY SCALING:` loot system.
  - Separate **3D Paperdoll Inventory (`I`)**, **180-Node Passive Skill Tree (`P`)**, and **10 Support Gems** socketable into skills.
- **Phase 2 (Next Zones & Deeper Content)**:
  - Additional real WoW long routes (`Duskwood Road`, `Westfall Coast`, `Stranglethorn Jungle`, `Tirisfal Glades`, `Barrens Highway`) with unique biome mobs and bosses.
  - Distinct zone-specific Town hubs (Goldshire Inn / Sentinel Hill / Crossroads) or waypoint network.
  - Crafting orbs / reroll currency dropped by elites, 3+ socket skill links, and unique/legendary items with bespoke passive powers.
- **Phase 3 (Endgame & Polish)**:
  - Tiered Map Modifiers (e.g., extra monster speed, elemental resistance, +pack density, +magic find).
  - Persistent save/load profiles on disk (`stash`, `gold`, `character`).
  - Full class talent flavor, custom boss mechanics (telegraphed slams, summons), and audio/VFX polish.

---

## 8. Torn of Elwynn — Design Deep-Dives (owner requests of 2026-11-28)

> Every feature below is specified **before** it is built, to the level of controls, numbers, edge
> cases, UI and how we verify it. A feature is "done" only when its checklist here is met. Status
> tags: **[designed]**, **[building]**, **[shipped]** (with the commit), **[verified in game]**.

### 8.1 Manual Combat: Skill Hotkeys & Targeting  **[shipped]** (`combat.rs`)

**Why.** The fork began as a 15-minute survivor game where every skill fires by itself. An ARPG lives
on deliberate button presses: choosing *when* to Frost Nova, saving Blast Wave for the champion
pack, holding Frostbolt on the boss. Manual casting also makes support-gem choices matter (you
press one or two skills, so you invest in them) and makes trigger gems (§8.2) a real design
decision instead of noise.

**Controls (default).**

| Input | Action |
|---|---|
| `1` `2` `3` `4` `Q` `R` | cast the skill in skill slot 1–6 (left to right on the hotbar) |
| hold the key | keep casting it whenever it comes off cooldown (PoE "hold to channel") |
| `Tab` | target the nearest enemy; pressing again cycles outward by distance (WoW) |
| left-click on an enemy | select that enemy as the target |
| left-click on empty ground | clear the target |
| right-mouse drag | orbit the camera (left drag no longer orbits, it would fight target clicks) |
| `Z` | toggle **Auto-cast** (the old survivor behaviour) for relaxed play or the test bot |
| `E` | interact (unchanged: portals, vendors); never a skill key |
| `I` | character screen (Tab is now targeting) |

**Targeting rules.**
1. A skill fired by key aims at the **selected target** if it is alive and within the skill's reach.
2. Otherwise it auto-picks like before (nearest / toughest / densest by skill kind), so a press is
   never wasted — WoW-style "smart cast".
3. Ground skills (Blizzard, Flamestrike, Consecration) land on the selected target, else on the
   densest cluster in reach, else at the cursor's ground point.
4. Self skills (shields, auras, totems) ignore targets.
5. If nothing is in reach, the press does nothing and costs nothing (no cooldown burned), and the
   hotbar slot flashes red for 0.3 s ("Out of range").
6. The selected target shows a **gold selection ring** label above its head (reusing the foe-label
   overlay) so you always know who you are hitting; it clears when the target dies.

**Hotbar.** The bottom-centre bar shows six slots with their key glyph (`1 2 3 4 Q R`), the skill
icon, its cooldown sweep and its rank. Slots whose skill is set to *trigger* (§8.2) show a small
lightning glyph and no key, because they fire by themselves.

**Edge cases.** Keys do nothing in town and while a menu is open; a skill changed in the inventory
keeps its slot's key; skills on cooldown queue nothing (no buffered spam).

**Verify.** Unit test: a key press with no target in reach leaves the cooldown untouched; with a
target it starts the cooldown. Auto mode turns `Auto-cast` on (it cannot press keys).

### 8.2 Trigger Gems & the Gem Library 2.0  **[shipped]** (`gems.rs`, `combat.rs`)

**Why.** With manual casting most players press one or two skills. Trigger gems let the other slots
contribute: a socketed skill **fires itself** when something happens, PoE "Cast on Critical Strike".
They also enable odd builds: a Warrior whose crits rain Blizzards, a Mage who explodes in Frost Nova
whenever hit.

**Trigger supports** (the supported skill no longer fires by key; it fires on the event):

| Gem | Event | Internal cooldown | Damage | Tag gate |
|---|---|---|---|---|
| **Cast on Kill** | the hero kills an enemy | 0.6 s | −10% | Spell or AoE |
| **Cast on Critical Strike** | any hero hit crits | 0.4 s | −20% | Spell |
| **Cast when Damage Taken** | the hero is hit for ≥5% max life | 1.0 s | +15% (risk pays) | any non-movement |
| **Cast on Boss Hit** *(new idea)* | the hero hits a boss/elite | 1.5 s | +25% | Spell |

Rules: the skill's own cooldown still applies after the internal cooldown (whichever is longer);
two trigger gems on one skill — the first one socketed wins (tooltip says so); a triggered cast
never consumes the hold-key path. Events are counted per frame so a crit storm does not fire 40
casts: at most one trigger per skill per internal cooldown.

**More gems (non-trigger), shipped with the triggers** (33 support gems in all):

| Gem | Effect | Gate | Why it is interesting |
|---|---|---|---|
| **Overcharge** | +60% damage, 40% longer cooldown | any | the "big button" gem: one press, one huge hit; pairs with Cast on Boss Hit |
| **Culling Strike** | kills normal monsters left under 10% life | offensive | cleans up the last sliver of a pack; useless on bosses on purpose |
| **Life Gain on Hit** | +4 life and 0.4% max life per enemy hit | any | multi-hit skills (Blizzard, Whirlwind) become sustain; single hits barely heal |
| **Minefield** | ground skills drop 2 extra zones (60% size, 50% damage) | Ground | carpets a road with Flamestrikes; spreads damage, does not focus it |
| **Controlled Destruction** | +30% spell damage, −10% crit chance | Spell | anti-synergy with crit builds and Cast on Crit: a real choice |
| **Faster Projectiles** | +20% cast speed, +10% damage | Projectile | the cheap, honest projectile gem for early sockets |

*Pierce* and *Echoing Shrine* are left out: the engine has no pierce path yet, and Spell Echo
already covers "cast twice".

**How it is built.** `gems::Trigger` (Kill, Crit, Hurt, BossHit) carries its event bit, internal
cooldown and hotbar glyph. `supports_apply` sets `SupportEffect::trigger` from the first trigger gem
in socket order. Events land in `Run::trigger_events` (kills, crits and boss hits in
`abilities::apply_hits`, big hits in `hero::hurt_hero`) and `cast_abilities` takes them once per
frame; a trigger slot fires only on its event and off its `Combat::trig_cd`, never on its key. The
hotbar shows `Kill`, `Crit`, `Hurt` or `Boss` in place of the key glyph.

**Verify.** Unit tests for each event path: a trigger skill does not fire on key, fires once on the
event, respects its internal cooldown.

### 8.3 PoE Density: Continuous Monster Flow  **[shipped]** (`enemies::plan_groups`)

**Why.** Packs every 25–30 yd read as a checklist. PoE feels good because the road is *full*: you
blast a big blob, walk ten yards, the next blob is already in view, sometimes two packs bleed into
one fight.

**Rules.**
- Pack count per road roughly **×2.5** (Elwynn 68 → ~170 groups), spacing 8–14 yd jittered, with
  lateral offset across the road's whole width (±9 yd, not ±4.5).
- Group size 4–8 (was 3–5); every 6th group is a **blob** of 10–14 weak monsters (PoE "white mob
  swarm"); every 15th is an elite pack with a champion leader as before.
- **Breathers**: after every ~12 groups, a 30–40 yd quiet stretch so the run has rhythm (fight,
  breathe, loot, fight) and loot labels can be read.
- Streaming radius 85 yd stays; at most 3 groups materialise per 0.5 s tick (frame budget) — raise to
  5 for blobs.
- Monster HP knobs (§ balance in AGENTS item 29) are revisited after density lands: more monsters
  each slightly weaker keeps clear speed similar but feels far bigger.

**Verify.** Auto-mode run: kills per minute roughly ×2 at equal hero power, frame rate ≥ 55.

**As built.** `plan_groups` walks the road from a 22 yd lead-in to 35 yd short of the boss, one
group every 8–14 yd, a 30–40 yd breather after every 12. Blob monsters have 45% health
(`BLOB_HP`) and never roll a champion affix, so a blob is a satisfying pop rather than a wall;
blobs stand in a wider ring (6.5 yd) so a dozen bodies do not overlap. Five groups materialise per
tick. A unit test checks counts, spacing, breathers and lateral bounds. Not yet watched in game:
the frame rate with ~50 awake monsters is the thing to check first.

### 8.4 Real WoW Towns as Hubs  **[building]** (Goldshire, Sentinel Hill, Darkshire)

**Why.** Azeroth already has iconic, lived-in towns. A tent camp in Northshire cannot compete with
the real Goldshire inn, the real Sentinel Hill tower or Darkshire's lamp-lit square, and using them
costs no art.

**Mapping.**

| Zone | Hub | Notes |
|---|---|---|
| Elwynn Forest | **Goldshire** (Lion's Pride Inn square) | road starts at Goldshire's east exit |
| Westfall | **Sentinel Hill** | road heads south to Moonbrook |
| Duskwood | **Darkshire** | road heads west to Raven Hill |
| Stranglethorn | **Booty Bay**? too far → **Grom'gol Base Camp**? Horde → use **Nesingwary's Expedition** camp | north-east road camp stays until traced |
| Un'Goro | **Marshal's Refuge** (if its tile is in the data) | else the current camp |
| Silithus | **Cenarion Hold** | north track start |

**Rules.** The hub keeps the real buildings and NPC-free streets; our service NPCs (merchant, gem
vendor, smith, trainer, stash) stand at sensible real spots (by the inn door, the smithy anvil,
the town square) instead of a generated camp; decorations are added only where a street is empty.
The safe radius covers the town; monsters never spawn inside it.

**Verify.** Stitched-map check of each hub point (dry, open, on a street) before shipping; a
screenshot per hub when windows are allowed.

**As built (first half).** A layout line `town_style real` makes a zone's hub a real town: only the
Map Portal, the five service NPCs and the stash are placed (`town_scene::TownStyle`), with no camp
props and no ambient townspeople, and the doodad clearing shrinks to 9-12 yd so the town keeps its
own lamps and carts. `service <portal|merchant|stash|gems|smith|trainer> dx dy` lines move any of
them (WoW yards from the centre), so a misplaced NPC is fixed in the text file, no code. Elwynn's
hub moved from the Northshire camp to **Goldshire's crossroads** (read off the stitched minimap:
the Lion's Pride Inn ~13 yd east, the smithy ~19 yd west; Smith Argus stands by the real smithy,
Marcus by the inn door). Sentinel Hill and Darkshire already sat in their towns and now drop the
camp. The HUD names the hub ("Goldshire (Town)"). **Not yet seen in game:** the first thing to
check with windows allowed is that no NPC stands inside a wall; the three remaining zones keep
the camp until their towns are picked.

### 8.5 Waypoint Portal Menu  **[shipped]** (`waypoint.rs`)

**Why.** Today the Map Portal sends you to *the* road of the current zone. A waypoint menu turns the
portal into a world hub and makes the six zones feel like one game.

**Menu.** Pressing `E` at the portal opens a parchment panel, *"Waypoints"*: a list of the six
zones, each with its level range, its highest tier reached, its current map modifiers and a small
lock if you have never been there. Below: *"Return to the road"* (§8.6) when a return point exists.
Clicking a zone travels there (loading screen) and drops you in that zone's hub; its own Map
Portal then starts its road. Unlocking: a zone unlocks when you first select it from the title
screen or when the previous zone's boss falls.

**As built.** `Phase::Waypoint` (paused, `Esc`/`E` closes) with two sections. *This zone*: one row
that names where it goes, "Enter the road: Westfall, Tier 3", "Return to where you left ..."
(§8.6) or "Onward: ..., Tier 4" after the boss. *Travel*: every other zone whose centre tile is in
the Data folder (the menu's own `zone_available` check), with its region. Travelling clears the
old road, keeps the tier (it is the character's progress), sets `Selection::stage` so the world
loads the new zone, and the hero lands in its town. Locks are left out for now: with only six
zones that load, every one is open. Not yet seen in game: the loading screen mid-run is the thing
to check.

### 8.6 Town Portal: Return Where You Left  **[shipped]** (`town.rs`)

**Why.** Recall (`T`) or death sends you to town; walking the whole road again to get back is a chore.
Diablo's town portal is the standard: go home, sell, come back to the exact spot.

**Rules.**
- On recall or death, store a **return point**: zone, tier, world position (a death stores the death
  position) and the road's pack state.
- In town, the portal's waypoint menu shows **"Return to <zone> (T3) — 640 yd in"**; taking it puts
  you back at that point with the packs you cleared still cleared.
- The return point is consumed on use, replaced on the next recall/death, and cleared when the boss
  falls.

**As built.** The road never despawned its groups on recall, so the return point is only
`Run::return_point` (a position): `recall_to_town` stores it (recall and death share that path, so a
death stores the body's spot), and the Map Portal's prompt turns into *"Return to where you left
Elwynn Forest (Tier 3)"*; entering puts the hero there with a banner giving the distance from the
road start. It is not saved across sessions on purpose: a fresh session re-plans the road, so the
old spot would point at a road whose groups were never cleared. The portal menu (§8.5) will list
it as its own row.

### 8.7 World Map (`M`)  **[shipped]** (`worldmap.rs`, with route notes)

**Why.** You asked for openable maps so routes can be planned and new roads proposed. A map also
makes the road legible: where am I, where is the boss, where did I die.

**Map screen.** `M` opens a full-screen map of the current zone built from the client's own minimap
tiles (the same picture `minimap_stitch` makes, assembled live): the traced road drawn as a gold
line, the hub as a banner, the boss as a skull, cleared and uncleared groups as grey and red dots,
the hero as an arrow, the return point as a blue portal. Mouse wheel zooms, drag pans. A legend in
the corner. (Later: a "route note" mode to draw a proposed road and save it to
`mod-layouts/notes/<zone>.txt` for the owner to share ideas.)

**As built.** `M` opens `Phase::WorldMap` (paused; `M`/`Esc` closes). On first open in a zone,
`build_world_map` finds the tile window around the road, town and boss (160 yd padding, at most
8x8 tiles), decodes each tile through `md5translate.trs` exactly as the minimap does, darkens it
slightly so the marks read, and burns the road into the picture (gold over a dark outline). The
picture lives only in memory: nothing is written to disk, so no Blizzard art leaves the MPQs.
Four times a second the live marks are drawn over a copy: the town (blue), every planned group
from `Spawner::packs` (red while it stands, grey once cleared; elites and blobs bigger), the boss
(orange, gone once slain), the return point (blue ring) and the hero (white). Wheel zooms around
the centre (0.2x-3x), left-drag pans; a legend sits top-left. A unit test checks the tile window
and pixel mapping (east is right).

**Route notes.** On the map, right-click drops a route point and Backspace removes the last; the
points are joined in order by a cyan line, the first one bigger. Every change is written to
`mod-layouts/notes/<zone>.txt` as a comment header plus one `road_wp <wowX> <wowY>` per point, the
same line the layout files use for roads, so a proposed route can be pasted into
`mod-layouts/<zone>.txt` and played as is (the layout reloads from disk). The notes load back when
the zone's map opens. The cursor's WoW coordinates show bottom-left. Unit test: pixel, screen and
text round trips.

**Play my route (2026-12-03).** No file editing needed to try a route: **Enter** on the map makes
the drawn points this zone's road for the session (`worldmap::play_route`): the road runs through
them in order, the boss waits at the last one, and the curated encounters placed along the old road
step aside. The map redraws with the new road. If the hero is already on this map's road, the
route takes over the next time the map opens. **Delete** puts the zone's own road back
(`restore_road`). The result shows on the map's status line. To keep a route for good, paste the
notes file's `road_wp` lines into the zone's layout file as before.

### 8.8 Items 2.0: PoE-style Prefixes, Suffixes and Tiers  **[building]** (affixes and tiers shipped)

**Why.** Today an item is "one implicit plus N random stats". PoE's itemisation is satisfying because
each item reads as a puzzle: up to **three prefixes and three suffixes**, each from a pool for that
item type, each in a **tier** (T1 best), gated by item level. You learn the pools, you chase T1s, you
craft the missing suffix.

**Rules.**
- Prefixes: damage, life, armour, flat damage, elemental amps. Suffixes: attack speed, crit, crit
  multiplier, resistances-like specials (dodge, fortify), speed, magic/gold find.
- Rarity sets the count: Normal 0, Magic 1–2 (≤1 prefix, ≤1 suffix), Rare 3–6, Epic 4–6 with one
  guaranteed T1–T2; Uniques stay fixed.
- Each affix has 5 tiers; tier availability by item level (T5 from ilvl 1, T1 from ilvl ~40); rolls
  are random within the tier's range.
- Tooltip shows *"Prefix: +38 Flat Damage (T2)"*, sorted prefixes then suffixes, tier colour-coded.
- Bases: each slot gets 3 bases with a different implicit (e.g. Weapon: Staff = spell amp, Sword =
  attack speed, Mace = flat damage).
- The forge's crafts become PoE-like: *Reforge* (reroll all), *Augment* (add one affix if space),
  *Annul* (remove a random affix), using the orbs.

**As built (first half).** `items::roll_affixes` replaces the old roller. Prefixes are power, life
and defences (`PRIMARY_AND_AMP_STATS`), suffixes speed, crit, reach and the like
(`SECONDARY_AND_AMP_STATS`), at most three each (one each on Magic). Counts: Magic 1-2, Rare 3-4,
Epic 4-6, random Legendary 6. Tiers T1-T5 multiply the base range by 2.4 / 1.9 / 1.5 / 1.2 / 0.9;
T5 rolls from item level 1, T4 from 6, T3 from 14, T2 from 24, T1 from 36, weighted 10/8/5/3/1.5
so T1 is a find. Epic guarantees one affix at the best or second-best tier its level allows. The
implicit scales gently with rarity; specials stay unranked. `Item::tiers` runs parallel to
`mods`, is saved as a ninth field (old saves load with no tiers) and the tooltip prints
"T2 prefix" on the right of each bonus, T1 orange and T2 purple. The forge's Reforge and Upgrade
reroll tiers too.

**Bases with their own implicits (shipped).** The implicit now comes from the base, not the slot
(`Slot::base_implicit`), so picking up a base is a choice:

| Slot | Bases and implicits |
|---|---|
| Weapon | Staff spell damage, Sword crit chance, Greatsword flat damage, War Axe crit multiplier, War Hammer physical damage |
| Head | Leather Hood crit, Mail Coif armour, Plate Helm life, Eyepatch crit multiplier |
| Chest | Robe spell damage, Leather Tunic agility, Chain Hauberk armour, Plate Cuirass life |
| Hands | Cloth Gloves cast speed, Leather Gloves crit, Mail Gauntlets extra strike, Plate Gauntlets flat damage |
| Feet | boots keep move speed; Plate Greaves trade it for life |
| Ring | crit |

Reforge and Upgrade keep the base's implicit. Items already in a save keep the implicit they
rolled. A test checks every base, through a drop and a Reforge.

**Augment and Annul (shipped).** Smith Argus gained PoE's two sharpest crafts, gold only (no orb,
so they stay a gold sink): *Augment* (200 + 60 x ilvl) adds one random affix on a side that has
room, rolling its tier by item level like a drop; *Annul* (80 + 30 x ilvl) removes one random
ranked affix: it may take the stat you hate, or your T1. Together they make a Rare a project:
annul the junk suffix, augment and pray. The forge refuses an Augment on a full item and an Annul
on an item without ranked affixes, with the reason. A test annuls a Rare bare and augments it
back to exactly three prefixes and three suffixes.

### 8.9 Shop 2.0  **[shipped]** (`town.rs`)

- Marcus's stock refreshes **every time you return to town** (not only on tier change) and scales with
  your level; 8 slots of gear, 1 guaranteed Rare, 1 "featured" item slightly above your level at a
  premium.
- **Buyback**: the last 6 items you sold can be bought back at their sale price (mis-click insurance).
- **Gamble** by slot: pay to roll a hidden item of a chosen slot; 2% chance of a unique.
- **Sell junk** in one click (all Normal/Magic in the bag), with a confirmation line showing the total.

**As built.** `Run::town_visits` counts arrivals (recall, death, travel) and
`MerchantStock::ensure_stocked` unpacks fresh wares on each one: six pieces at
`shop_ilvl` = max(tier x 2 - 1, hero level), at least one Rare, a **featured** Epic three item
levels above at twice the price (marked "FEATURED:"), and two skills. **Buyback** keeps the last
six sales (single sells and junk sales) at what they sold for. **Gamble** has one button per slot
(75 gold): 2% a unique of that slot, 8% Epic, 30% Rare, else Uncommon. **Sell junk** sells white
and green gear only, never skills, gems or uniques; everything sold goes to buyback. A unit test
covers restock-per-visit, the guaranteed Rare, the featured premium, buyback order and slot
gambling.

### 8.10 Passive Tree 2.0  **[shipped]** (~670 nodes, three wheel rings, stat highlight, masteries)

**Problems today.** Some nodes overlap (positions computed on rings collide), and ~180 nodes is small
for PoE-style planning.

**Rules.**
- A layout pass that guarantees a minimum distance between any two nodes (relaxation: push apart
  overlapping nodes, then snap links), verified by a unit test.
- Grow to ~400 nodes: each attribute wing gains clusters (small wheels of 6 minors around a notable,
  PoE's "cluster" look), and every keystone sits at the end of a long branch.
- Masteries per wing (a pick-one node offering one of three effects).
- The screen keeps pan and zoom; a search box highlights matching nodes.

**As built (first half).** `tree::relax` pushes apart any two nodes closer than their radii plus
14 px (the Origin stays put), and the test `no_two_nodes_overlap` holds every pair to it. The canvas
grew to 1800 px and the allocation mask to 512 bits (`TREE_WORDS = 8`; old 4-word saves still load).
An outer ring of **21 cluster wheels** was appended *after* the original nodes, so every saved
allocation keeps its index: per wing five themed wheels (Strength: Bloodthirst, Unstoppable Charge,
Skullsplitter, Shieldwall, Rend and Tear; Agility: Eagle Eye, Quickdraw, Ambush, Wind Walker,
Hundred Cuts; Intelligence: Living Bomb, Shatter, Shadow Weaving, Divine Fury, Moonkin Form), each a
path node from the wing's rim, a ring of six minors (the theme stat at a third of the notable's value,
alternating with the wing's attribute) and the notable in the middle; and two hybrid wheels on each
bridge (Bladestorm, Rampage, Arcane Archer, Trueshot Aura, Crusader Strike, Seal of Command). The
tree went from 181 to 349 nodes.

**Second growth.** Two more rings: seven themed wheels per wing at 900 px (Mortal Strike, Shield
Slam, Last Stand; Aimed Shot, Slice and Dice; Pyroblast, Ice Barrier, Shadowform, ...) and five
at 1090 px (Avatar, Execute, Blood Craze; Vanish, Cold Blood, Adrenaline Rush; Combustion, Icy
Veins, Lightwell, Hurricane), each fed by the nearest wheel of the ring inside, plus a hybrid
wheel on each bridge (Whirlwind, Arcane Shot, Holy Strength). At the very edge, **six far
keystones**, two per wing, each with a price:

| Keystone | Wing | Bonus | Price |
|---|---|---|---|
| Unbreakable | Strength | +14 armour, +10% fortify | -12% move speed |
| Bloodlust | Strength | +30 damage, +15% extra strike, leech | -10% life |
| Ghost Step | Agility | +15% speed, +15% dodge | -8 armour |
| Eagle's Talons | Agility | +40% crit multiplier, +10% crit | -10% cast/attack speed |
| Elemental Overload | Intelligence | +30% spell, fire and frost damage | -15% life |
| Mind over Matter | Intelligence | +30 intelligence, +15% fortify, +10% life | -10% all damage |

The canvas is 2600 px and the mask 1024 bits (`TREE_WORDS = 16`; old saves load). About 670
nodes. **Stat highlight:** header buttons (Life, Defence, Crit, Speed, Spell, Elemental, Physical,
Area) light every matching node cyan, keystones included by their bonuses: PoE's search, without
typing.

**Third growth (~980 nodes, 5.4x the original 181).** Two more rings beyond the far keystones:
seven wheels per wing at 1400 px (Colossus Smash, Shield Wall, Berserker Rage; Killing Spree,
Evasion, Blade Flurry; Flamestrike, Frost Nova, Shadow Bolt, Arcane Missiles, Evocation, ...) and
five at 1600 px (Titan's Blood, Ravager, Bloodbath; Shadow Dance, Mutilate, Ghostly Strike;
Inferno, Ice Lance, Dark Pact, Divine Spirit, Tranquility), plus a hybrid wheel on each bridge
(Cleave and Volley, Spellsword, Paladin's Oath). The canvas is 3500 px; zoom goes out to 0.18x to
see it whole. This uses the 1024-node mask almost fully: a further growth needs `TREE_WORDS = 32`.

**Masteries.** One per wing, beside the middle wheel of the first ring: *Warlord's* (+15% life /
+10% physical damage and area / +8% extra strike), *Huntmaster's* (+8% crit / +12% speed / +8%
dodge), *Archmage's* (+15% spell damage / +1 to all skills / +10% fortify). Taking one costs a point
like any node; clicking it again switches the effect for free, so a build can retune for a boss
without a respec. The tooltip lists all three, the chosen one marked. The choice is saved
(`mastery` line). A test checks each mastery exists once and that switching moves the stats.

### 8.11 Potion Belt (PoE flasks in WoW clothing)  **[shipped]** (belt and reagent mods)

**Why.** With manual combat the hero needs an answer to a bad pull other than "recall". PoE's flask
belt is that answer, and WoW already has the art and the fantasy: healing potions, mana potions,
elixirs, Free Action Potions.

**Belt.** Five potion slots on the hotbar's left, keys `Shift+1..5` (the number row is skills).
Each potion has **charges** (a bar under the icon), refilled by kills (1 charge per normal monster,
3 per champion, 10 per boss) and fully in town.

| Potion (WoW icon) | Use cost / max | Effect | Notes |
|---|---|---|---|
| Healing Potion (`INV_Potion_51`) | 15 / 45 | heal 40% max life over 3 s | the staple; instant 25% if rolled *Seething* |
| Elixir of the Mongoose (`INV_Potion_32`) | 20 / 50 | +12% speed, +5% crit for 6 s | offence |
| Stoneshield Potion (`INV_Potion_69`) | 25 / 50 | +60 armour, +10% fortify for 5 s | before a boss slam |
| Elixir of the Giants (`INV_Potion_61`) | 20 / 40 | +15% area, +10% damage for 6 s | replaces Free Action: monsters never slow the hero, so it had nothing to cure |
| Swiftness Potion (`INV_Potion_95`) | 15 / 45 | +30% move speed for 3 s | dodge slams, run past blobs |

**Potion mods** (drop like gear, slot "Potion"): one prefix and one suffix, e.g. *Seething*
(instant heal, -30% amount), *Bubbling* (+50% heal, slower), *of Staunching*, *of Heat* (+charges
on crit). Potions are a sixth gear category with their own bag icon.

**Verify.** Unit tests: charges refill on kills and cap; using a potion without charges does
nothing; effects expire. HUD: the charge bars visible at a glance.

**As built (first half).** `potions.rs`: the five potions above with fixed numbers on `Shift+1..5`
(the skill keys stay quiet while Shift is held). `Run::potion_charges` refill on kills (1 / 3 / 10)
and fill on arrival in town; `Run::potion_t` timers run on game time and feed `Run::stats` last, so
Swiftness multiplies the final speed. The belt sits bottom-left: icon, slot number, a charge bar
(green when a use is ready, red when short) and a gold edge while the potion acts; hovering shows
its tooltip.

**Reagents (second half, shipped as belt mods rather than potion items).** Bosses (35%) and
champions (5%) drop an alchemical reagent, a big green wisp picked up like an orb. It puts a mod on
one belt potion, replacing any it had: *Enduring* (lasts 50% longer), *Ample* (40% more charges),
*Concentrated* (30% cheaper per use), or, on the Healing Potion only, *Seething* (30% of life at
once instead of 40% over 3 s: the panic button). The potion takes the mod's name ("Seething
Healing Potion"), the tooltip says what it does, and the mods are saved (`potmods`). Mods were
chosen over separate potion items so the belt stays five fixed slots with no inventory juggling.

### 8.12 Loot Filter  **[shipped]** (`items::label_shown`)

**Why.** Density (§8.3) plus PoE-style affixes (§8.8) means many drops. PoE players live by their
loot filter; without one, the screen fills with white boots.

**Rules.** A three-way toggle on `Alt` held (show all) and a setting in the pause menu:
*Show all*, *Hide normal* (white gear labels and beams hidden, still picked up by walking over),
*Strict* (also hides Magic gear below the hero's level - 5). Uniques, Epics, skills, gems and orbs
are never hidden. Items with a **T1 affix** get a gold border on their label ("T1!"), the PoE
"good base" thrill, so tiers pay off on the ground and not only in the tooltip.

**As built (first part).** Ground labels already hid white and green gear (the *Hide normal*
setting is the default). Now any gear with a T1 affix is labelled even when it is Magic, and its
label reads "T1  <name>".

**Second part.** Every drop now gets a label with a class: *Junk* (white and green gear), *Normal*
(Rares), *Outlevelled* (Rares five or more levels under the hero when they dropped) and *Always*
(Epics, uniques, skills, gems and anything with a T1 affix). `L` cycles the filter, with a banner:
*Normal* hides Junk; *Show all* hides nothing; *Strict* also hides outlevelled Rares. Holding `Alt`
shows every label whatever the mode, PoE's habit. Hidden items are still picked up by walking
over them; the filter only quiets the screen. Not saved across sessions yet.

### 8.13 Atlas of Roads (zone progression)  **[shipped]** (`waypoint.rs`)

**Why.** Tiers go up forever on one road; a long campaign wants a map of goals.

**Rules.** The waypoint screen (§8.5) grows an *Atlas* tab: each zone shows its highest tier
cleared and a **completion star** for each of: boss killed at tier 3, 6 and 9. Every star grants a
permanent +1% magic find and one passive point (the PoE atlas-bonus feeling). Zone unlocks follow
WoW's level path: Elwynn -> Westfall (tier 2 cleared) -> Duskwood (tier 4) -> Stranglethorn ->
Un'Goro -> Silithus. Saved with the character.

**As built.** `Run::zone_best` keeps the highest tier whose road boss fell in each zone,
`Run::zones_seen` the zones visited, and `Run::stars_claimed` the stars already paid; all three are
saved. `track_atlas` watches for a fallen boss and pays each new star at once (+1 passive point,
banner); `Run::stats` adds +1% magic find per star. The waypoint screen shows every zone's best
tier and stars, and an atlas line with the total. Locked zones appear dimmed with the reason
("Locked: slay Westfall's Tier 2 boss"); clicking one repeats it. A zone you have visited stays
open, and zones off the path are always open. A unit test walks the unlock chain.

### 8.14 Shrines on the Road  **[shipped]** (`road_events.rs`)

**Why.** Diablo II and PoE scatter shrines along the way: a moment of "yes!" that turns the next
fight into a power trip. They also reward exploring the road's edges and give the density (§8.3)
something to be spent on.

**Rules.** One shrine roughly every 140 yd of road (never inside a breather), placed at the road's
edge. Walking within 2.5 yd takes it (no key: shrines must never interrupt a fight); it then goes
dark for the rest of the run. One buff at a time per shrine type; a new shrine of the same type
refreshes, a different type stacks.

| Shrine (WoW art) | Buff | Duration | Feel |
|---|---|---|---|
| **Shrine of Fury** | +40% damage | 20 s | the classic power spike |
| **Shrine of Haste** | +30% cast speed, +20% move speed | 20 s | zoom through a blob |
| **Shrine of the Titans** | +60% area of effect | 20 s | everything explodes |
| **Shrine of Fortune** | +100% magic find, +100% gold | 30 s | slow down and loot |
| **Shrine of Renewal** | full heal, potions refilled | instant | the panic button on the road |

A banner names it ("Shrine of Fury: +40% damage for 20 s"), the HUD shows the remaining seconds
under the hotbar, and the shrine's glow goes out. On the `M` map shrines are small gold diamonds.

### 8.15 Rampage (kill streaks)  **[shipped]** (`road_events.rs`)

**Why.** Diablo III's *Massacre* bonus: a counter that rewards keeping the momentum up through
dense packs. It is the reason density feels good.

**Rules.** Each kill within 3 s of the last extends the streak; the counter shows centre-top
("Rampage x27"). When the streak breaks (3 s without a kill) the hero gets bonus XP:
`streak^1.3 x 2` XP for streaks of 10+ and a banner by size: *Rampage* (10+), *Slaughter* (25+),
*Massacre* (50+), *Annihilation* (100+). While the streak is 25+ the hero moves 10% faster: the
road pulls you forward.

### 8.16 Strongboxes  **[shipped]** (`road_events.rs`)

**Why.** PoE's strongboxes: a risk-reward event on the road. You see the chest, you know opening it
means a fight, you choose when.

**Rules.** One strongbox per ~250 yd of road (WoW `TreasureChest01` art), interacted with `E`. Opening
it summons two waves of monsters around it (6 then 8, one champion each, 2 s apart) and, once both
waves are dead, the box spills its loot: three items at +1 rarity step, one guaranteed Rare, and
a 20% chance of a crafting orb. The waves are tier-scaled like the road. If the hero walks 40 yd
away the event fails and the box stays closed (try again later).

### 8.17 Boss Mechanics 2.0  **[shipped]** (`enemies.rs`, `road_events.rs`)

**Why.** Every boss today winds up the same Thunder Clap. A fight is a pattern to learn; three
patterns per boss make the end of the road memorable.

**Rules.** The road's area boss rotates through three moves (elite leaders use the first two):
1. **Thunder Clap** (existing): 1.1 s wind-up, 7 yd circle, 2.5x damage. Step out.
2. **Shadow Pools**: every 12 s the boss marks three spots near the hero (a dark disc grows for
   1.5 s), each then hurts for 1.5x damage per second for 5 s while the hero stands in it. Keep
   moving.
3. **Charge**: the boss lowers its head (0.8 s, a banner), then rushes to where the hero stood
   at 3x speed, hitting for 2x on contact. Sidestep.
Below 30% life the boss **enrages**: +30% speed, moves come 30% faster, banner "<name> enrages!".

**As built (8.14-8.17).** `road_events.rs` plans shrines and strongboxes from the road's groups when
a tier is seeded: every 11th group hosts a shrine (the five kinds in turn), every 19th a strongbox,
set a few yards aside on dry open ground and streamed in within 85 yd. The shrine is a small
arcane portal (the Map Portal art at 7% scale); walking within 2.5 yd takes it. The strongbox is
`TreasureChest01`: `E` opens it, two waves (6, then 8 two seconds later, one champion each) spawn
around it on a camp id of their own, and when both are dead the box drops loot as two boss kills
(gear and skill guaranteed, orbs, a chance of a unique). Rampage: every kill within 3 s extends
the streak (counter centre-top from 5 kills); a streak of 10+ pays `n^1.3 x 2` XP when it ends,
named Rampage / Slaughter / Massacre / Annihilation; 25+ gives +10% speed while it lasts. Shrine
timers show beside the counter. Both kinds show on the `M` map (gold shrines, brown boxes).
Boss: every 12 s the road boss marks three spots (on the hero and 5 yd to each side) with Rain of
Fire; after 1.5 s of warning they burn for 5 s (a boss hit per second while inside, 3 yd). Every
9 s, when the hero is 8-30 yd away, it lowers its head for 0.8 s aimed at where the hero stood,
then rushes at triple speed for up to 1.2 s, hitting for 2x on contact. Below 30% life it enrages
(+30% speed, its timers run 30% faster). Unit-tested: the plan, streak rewards and shrine stats.
Not yet seen in game: the boss moves especially need a look for fairness.

### 8.18 One Town, a Map Device and Cycles  **[shipped]** (`waypoint.rs`, `town.rs`)

**Why (owner's call, 2026-12-01).** Games like *Shadow Dungeon* keep one town and send you out
through a portal to many instances. One hub is easier to make great (one set of NPC spots to
polish, one place to learn) and it turns the zones into a clear progression instead of six
little towns. This replaces §8.4's per-zone towns and §8.5's waypoint list.

**Rules.**
- **Goldshire is the only town.** Recall (`T`), death and a finished map all bring the hero home;
  outside Elwynn that is a load (the loading screen), inside it a teleport.
- **The portal is a Map Device.** It lists the six zones as maps in WoW's level order, each with its
  own tier: Elwynn 1, Westfall 2, Duskwood 3, Stranglethorn 4, Un'Goro 5, Silithus 6.
- **Cycles.** The same six maps repeat as *Nightmare* (tiers 7-12) and *Hell* (13-18). Tier drives
  monster level, health, damage and the map modifiers (§ AGENTS item 35), so a Nightmare
  Westfall is a different fight from a Normal one. Tabs at the top of the device switch cycles.
- **Unlocks.** A map opens once the tier before it is cleared anywhere (so maps open one by one);
  a cycle opens once the six maps of the cycle before it are cleared. Locked rows say why.
- **Stars.** One per map per cycle cleared (18 in all), each +1 passive point and +1% magic find.
- **Finishing a map.** The boss's exit portal now reads "Map complete: return to Goldshire"; the
  device has the next map.
- **Return where you left** (§8.6) still works across zones: the device's top row loads that
  zone and lands the hero on the spot (its road is planned afresh when it was another zone).

**How it is built.** `town::hub_stage()` names Elwynn the hub; the town is spawned only there.
`recall_to_town` teleports inside the hub zone and otherwise sets `Run::go_home`, which
`waypoint::go_home` turns into a clean road and `Selection::stage = hub`. `drive_hero`, on a
zone load, lands the hero in town, at the road start, or on `Run::pending_return`. A new run always
starts in Goldshire. A unit test checks map tiers, unlock order, cycle unlocks and stars.

**Loot follows the map.** A drop's item level is the hero's level plus two per tier above the first
(`items::drop_ilvl`), bosses three more: a Nightmare map drops items 12-22 levels above the hero,
Hell 24-34, so the T1 affixes (item level 36) are Hell's prize. The device shows each map's
modifiers and its item-level bonus.

**Difficulty follows the map, not the clock.** The survivor game scaled monster health, damage
and its roster by minutes played (`run.elapsed` against the old 15-minute run), which kept
climbing forever in a session. `enemies::map_clock` now feeds those same curves from the tier:
tier 1 is the old minute zero, tier 18 the old fifteenth minute. An hour in town no longer
hardens Elwynn; Hell maps bring the zone's toughest monster types.

### 8.19 Corrupted Maps (risk for reward)  **[shipped]** (`waypoint.rs`, `enemies::map_effect`)

**Why.** PoE's best decisions happen at the map device: how much danger to buy for how much loot.
A toggle on the device makes every map a small bet.

**Rules.** The device has a "Corrupt the next map" toggle. The next map picked gets one more
modifier, drawn from those its tier does not already roll (Swift, Brutal, Hardy, Swarming, Rich,
Savage), and +30% magic find on top of the modifiers' own. The toggle resets after use, so it is
always a fresh choice. The road HUD lists the corruption with the tier's own modifiers.
`enemies::map_mods` / `map_effect` are the single source for a map's modifiers; spawning, pack
sizes, drops and the HUD read them. A unit test checks that the corruption joins the modifiers
and pays its magic find.

### 8.20 Map Completion  **[shipped]** (`waypoint.rs`, `abilities.rs`)

**Why.** The end of a map should feel like an ending: a summary, and a reward for pushing into a
tier you have never beaten.

**Rules.** When the road boss falls the banner sums the map up: "<Boss> slain! Map cleared in
6:32 with 214 kills. The portal ahead leads home." (the clock and kill count start when the map
is picked at the device). The **first clear** of a map at a tier pays a bonus on top of the boss's
own drops: one more boss-grade treasure at the hero's feet and `50 x tier` gold, with a banner.
Replaying a cleared map pays only its normal loot, so pushing new tiers is always the better deal.

### 8.21 Torment: the Endless Endgame  **[shipped]** (`waypoint.rs`)

**Why.** An ARPG's last cycle must not be a wall. Diablo's Torment levels and PoE's map tiers keep
a reason to push forever: a harder map always exists, and it always drops better items.

**Rules.** Clearing all six Hell maps opens **Torment I** (tiers 19-24), and every cycle after
opens the next (Torment II 25-30, III 31-36, ...). Nothing caps: monster health and damage keep
climbing past the old fifteen-minute curve (`enemies::map_clock` goes beyond it), item level
keeps rising by two per tier, and every map keeps three modifiers plus an optional corruption.
The device shows Normal, Nightmare and Hell, then the highest open Torment and the next (locked)
one, so the tab row stays short. Stars stop at Hell (18 in all): Torment's reward is the loot.
Monsters give +8% experience per tier above the first (`enemies::monster_xp`), so levelling keeps
pace with the rising XP curve: a tier-19 map teaches about 2.4x what tier 1 does.

### 8.22 Signature Boss Loot (target farming)  **[shipped]** (`items::BOSS_UNIQUES`)

**Why.** In PoE and Diablo you farm a boss because of what it drops. With only random uniques, the
best map is always simply the hardest one; signature drops give every map its own reason to run.

**Rules.** Each map boss has three signature uniques and a 25% chance per kill to drop one of
them (three item levels above the map, on top of its normal loot and its 15% random unique):

| Map | Signature uniques |
|---|---|
| Elwynn Forest | Ring of the Gilded Hoard, Boots of the Shadow Flame, Signet of the Unbroken |
| Westfall | Gloves of the Hypnotic Flame, Shadowcraft Tunic, Helm of the Executioner |
| Duskwood | Benediction, Crown of the Fallen King, Robes of the Archmage |
| Stranglethorn | Rhok'delar, Ashkandi, Gauntlets of Annihilation |
| Un'Goro | Sulfuras, Greatstaff of the Guardian, Sabatons of the Juggernaut |
| Silithus | Thunderfury, Band of Accuria, Breastplate of the Undying |

The Map Device shows each map's boss treasure under its row, and a banner calls the drop. A unit
test checks every name exists and no unique is on two bosses.

### 8.23 Controls Card (`H`)  **[shipped]** (`help.rs`)

Manual combat, potions, the map, the filter and the device brought a dozen new keys. `H` shows
a see-through card at the left of the screen with every key, grouped (move and look, fight, loot
and town, screens). It does not pause, so a new player (the owner's brother) can keep it open
while learning; the town's welcome banner points to it. A unit test keeps the card in step with
the new keys.

### 8.24 Death Recap  **[shipped]** (`hero::death_recap`)

A death should teach. The hero remembers the last blow (who, which move, how hard:
`Run::last_hit`, set by attacks, slams, charges and the boss's fire), and the death screen's line
reads "Killed by Hogger's slam (329 damage). Step out of the circle while a boss winds up.": one
tip per move (slam, charge, fire, plain attacks).

### 8.25 Bag Sort  **[shipped]** (`Run::sort_bag`)

Denser roads fill the 24-slot bag fast. A **Sort** button on the character screen's backpack
header orders it best first: gear by rarity (uniques first) then item level, then skills, then
support gems; empty slots last. A unit test checks nothing is lost and the order holds.

### 8.26 Endgame Texture  **[shipped]** (`enemies::champion_share`)

Higher tiers should feel *different*, not only bigger numbers: the share of groups led by a
champion grows from 20% at tier 1 by 1.5% per tier to at most 45% (Hell maps are full of named
threats), and strongbox waves gain one monster per cycle (Nightmare 7 and 9, Hell 8 and 10, ...).

### 8.27 Stash: Deposit All, and a lost-item fix  **[shipped]** (`town::Stash`)

The stash gained a **Deposit All** button (the whole bag in one click, stopping when the stash is
full; whatever does not fit stays in the bag). Found while adding it: storing one item into a
full stash used to take it out of the bag and then drop it; the stash now checks for room first
and puts the item back if anything fails. A unit test fills the stash to two free slots and checks
nothing is lost.

### 8.28 Save on Pause  **[shipped]** (`save::save_on_pause`)

The autosave runs every 15 s while playing, and the pause menu's Quit exits at once, so a forge
craft, a purchase or a stash move just before quitting could be lost. Opening the pause menu now
saves immediately, but only once the class's save has been loaded, so an empty run can never
overwrite a character.

### 8.29 Boss Health Bar  **[shipped]** (`boss_bar.rs`)

With three moves and an enrage, a boss fight needs a clock. While the road's boss is awake, a
wide bar at the top centre shows its name and health in percent; below 30% the bar turns
orange-red and reads "ENRAGED". It hides when the boss dies or the hero leaves.

### 8.30 Reagents at the Quartermaster  **[shipped]** (`town::reagent_price`)

Gold piles up once gear is good; an ARPG needs sinks that still feel like progress. Marcus sells
an alchemical reagent for `200 + 25 x tier` gold, applied at once like a dropped one (a random mod
on a random belt potion, replacing what it had). It turns spare gold into potion upgrades and
lets a player chase a Seething Healing Potion without waiting on boss drops.

## 9. Next Designs (written during the owner's playtest, not built yet)

### 9.1 A Signature Mechanic per Map Boss  **[shipped]** (`boss_twists.rs`)

**Why.** Every road boss shares slam, fire and charge. Each map should end with a fight you
remember by name, the way Diablo's act bosses are each a different test.

| Map | Boss twist (on top of the shared moves) | What it tests |
|---|---|---|
| Elwynn Forest | **Pack Leader**: calls two wolves (champion adds) at 75% and 40% life | target priority (kill adds or burn the boss) |
| Westfall | **Defias Explosives**: drops three bombs that explode after 2.5 s (red circle on the ground) | spatial awareness |
| Duskwood | **Night Terror**: every 15 s the light dims for 3 s and the boss heals 5% unless hit | sustained damage |
| Stranglethorn | **Venom**: hits stack a poison (2% max life per second, 3 stacks) that a Healing Potion cleanses | potion timing |
| Un'Goro | **Eruption**: the boss's fire pools are larger and leave 10 s of burning ground (shrinking arena) | positioning over time |
| Silithus | **Burrow**: at 66% and 33% the boss burrows, reappears under the hero after 2 s (dust telegraph) | constant movement |

Mechanics scale with the cycle: Nightmare adds a second wave of each, Hell shortens telegraphs
by 20%, Torment adds the next map's twist as well (two twists at once).

**As built.** Bombs and the burrow exit reuse the fire pool's Rain of Fire marker as a burst
(`road_events::PoolReq::burst`: warns, then hits once). Venom is 2% of max life per stack per
second, 3 stacks (4 from Nightmare), wears off 8 s after the last blow; the belt's Healing Potion
cleanses it. Night Terror mends 5% over 3 s (7.5% from Nightmare); any damage breaks it. The
Duskwood "light dims" part is not built (no lighting hook yet). Nightmare: Pack Leader calls four
adds per call, six bombs per volley, three burrows (75/50/25%). The Map Device lists each map's
twist(s) for the chosen cycle, and the death recap names bombs, burrows and Venom with a tip.

### 9.2 Gem Quality  **[shipped]** (`gems::quality_*`, `forge.rs` Polish)

**Why.** Support gems are static once socketed; PoE's quality turns a found gem into a
long-term upgrade target.

**Rules.** Support gems drop with 0-10% quality (higher on harder maps); each 1% quality adds a
small gem-specific bonus (Empower: +0.5% damage per 1%; Faster Casting: +0.25% cast speed per 1%).
A new crafting orb, *Gemcutter's Prism*, adds 5% quality up to 20%. Tooltips show quality and
its bonus; the save stores it per socket.

**As built.** One rule for every gem, so it reads at a glance: each 1% quality is 0.5% *more*
damage for the linked skill (+10% at the 20% cap), only when the gem fits the skill. Drops roll
0-4% on the first map, the ceiling rising one per tier to 10%. Instead of a new orb, Smith Argus
**polishes** a gem in the bag (+5% for `50 + 20 x quality` gold: 50, 150, 250, 350 to reach 20%),
another gold sink for the chapter-10 economy. A support's `Item::level` holds its quality (saved
as is); sockets keep it in `Inventory::quality` (saved as the socket line's fifth field; old saves
read 0). Bag and socket tooltips show "Quality 15%: 7.5% more damage to the linked skill".

### 9.3 Co-op with the Brother (future, large)  **[idea]**

**Why.** The owner plays with their brother. The engine is a WoW client with a protocol layer, so
a two-hero session is conceivable but large: a host runs the simulation (monsters, loot, the road)
and a guest sends inputs and draws the host's world. First step would be local split-screen or
a "second hero on the same keyboard/controller" mode, which needs no networking. To be scoped
with the owner before any work.

### 9.4 Crafting Bench Recipes  **[shipped]** (`items::RECIPES`, `forge.rs`)

**Why.** Reforge/Augment/Annul are random. PoE's bench gives *deterministic* crafts for a price:
the safety net that lets a player finish an item.

**Rules.** Smith Argus learns recipes from first clears (each map's first clear teaches one): e.g.
"+20-25 flat damage (prefix)", "+8% crit (suffix)", "+12% life (prefix)". A bench craft adds that
exact affix if the side has room, costs gold and one orb, and only one bench affix per item (marked
"crafted" in the tooltip; removable for free).

**As built.** Six recipes in atlas order: Elwynn +flat damage (prefix), Westfall +life (prefix),
Duskwood +crit (suffix), Stranglethorn +haste (suffix), Fire Plume +spell amplifier (prefix),
Silithus +movement speed (suffix). A recipe is known once that map's boss fell at any tier (no new
save field: `Run::zone_best`). The value is a middle-of-range T3 roll at the item's level, so it
finishes an item rather than making it. Cost is gold only, `40 + 10 x item level` (a T1 Elwynn
clear pays for about three), a gold sink sized for the chapter-10 economy. The crafted affix is
tier 9 in `Item::tiers` (saved as is), counts against the side cap, reads "crafted prefix" in the
tooltip, and the bench's "Remove crafted affix" button strips it for free.

## 10. Economy & Progression (owner's playtest, 2026-12-02)  **[shipped]** (`balance.rs` + knobs)

**What the owner found.** From the first map a new hero reaches very high levels; the first map has
too many monsters for a beginner; skills one-shot everything; within 5-10 minutes skill gems make
the hero blast everything; far too many items drop to handle; one run gives thousands of gold, so
the shop means nothing.

**Why (the numbers).** The road was made 2.5x denser (§8.3) but the rewards per kill stayed tuned
for the old survivor horde. Elwynn tier 1 held ~720 monsters x 2-4 XP against a curve needing 5 XP
for level 2 (a full clear ended near level 20); gear dropped from 8% of kills (~80 items), gold
from 55% (~4,000), an Epic sold for rarity x item level (thousands), and skill gems ranked up every
120 x rank XP (rank 6 inside the first map). Monsters started at ~32 health against a 17-damage
Frostbolt and grew with the hero's level instead of the map's.

**Targets (per map, at the map's own level).**

| Measure | Normal T1 (Elwynn) | Normal T6 (Silithus) | Rule |
|---|---|---|---|
| Monsters | ~250 | ~700 | density ramps in over the first six tiers |
| Hits to kill a normal monster | 3-4 | 3-4 | monster health follows the *map*, not the hero |
| Levels gained in a clear | 1 -> ~5 | ~17 -> ~20 | XP falls off when over-levelled |
| Gear drops | 10-15, mostly white/green | 20-30 | an Epic every map or two |
| Skills / gems | ~3 / ~2 | ~6 / ~5 | |
| Gold | 200-500 | 700-1,800 | +10% per tier; a shop Rare costs a fair share of a map's gold |
| Skill gem rank-ups | 1-2 | 1-2 | rank 8 near the end of Normal |

**Rules.**
1. **Area level.** Every map has an area level: `2 + 3.5 x (tier - 1)` (Elwynn 2, Silithus ~20,
   Nightmare 23-41, Hell 44-62). Monster health and damage follow the tier only (the hero-level
   catch-up is gone); a normal monster takes 3-4 hits from an on-level hero.
2. **Over-level penalty (PoE).** Kill XP is full up to area level + 3, then 75% / 50% / 25%, and 5%
   from 7 levels over. Farming Elwynn stops paying at about level 6: the way up is the next map.
3. **A steeper curve.** `xp_to_next(l) = 30 x l^1.5 + 20` (level 2 needs 50, level 10 ~970,
   level 20 ~2,700, level 40 ~7,600).
4. **Skill gems learn slower.** Rank N+1 needs `600 x N` skill XP (was 120 x N), and gems take the
   same over-level penalty.
5. **Density ramps in.** Tier 1 groups are 2-4 strong and 14-22 yd apart with blobs of 5-7; the
   numbers grow to the full 4-8, 8-14 yd and blobs of 10-14 by tier 6.
6. **Fewer, better drops.** Gear 3.5% of kills (was 8%), champions x3 (was x4); skills 1% (was
   2.5%), gems 0.8% (was 2%); Rare 12%, Epic 2% of gear (was 13% / 4%).
7. **Gold.** 30% of kills (was 55%), `(2 + 0.5 x xp)` gold, x1.10 per tier; bosses
   `40 + 25 x tier`. Items sell for a rarity base x `(1 + 0.15 x item level)` (Common 2, Uncommon 5,
   Rare 15, Epic 40, Unique 100), so selling is pocket money, not a fortune; shop prices follow.

A unit-test model (`balance.rs`) walks one planned Elwynn tier-1 road with these rates and checks
the targets above (monster count, levels, drops, gold), so later tweaks cannot silently break
the curve. Everything here is a starting point to tune by playing.

### 10.x Follow-ups to the economy pass  **[shipped]**

**Death costs progress, not just gold** (`balance::death_xp_loss`). PoE's rule, gentler: respawning
takes 5% of the current level's XP in Normal, 10% in Nightmare, 15% in Hell, up to 25% in Torment,
and never more than the XP banked towards the next level (no de-levelling). The respawn button and
banner say what was lost. A death in Hell now hurts, so the boss telegraphs matter.

**Auto-salvage** (`items::auto_salvage`). Drops were already cut, but every white still walked
into the bag (pickup is by magnet). Now gear that the active loot filter hides, for a slot the hero
already wears, turns into its sell value in gold on pickup ("Salvaged Worn Boots: +4 gold"): white
and green under Normal, outlevelled Rares too under Strict. A T1 affix is never salvaged, an empty
slot still equips the piece, and "Show all" (L) picks up everything as before. The bag now holds
what is worth a look.

**Two starter skills** (`balance::starter_aoe`). A fresh hero used to own one single-target
skill (Frostbolt, Smite, Arcane Shot...) against groups of 2-4 while skills drop at 1%: the owner's
"skills just do one single shot". Every class now also starts with a pack-clearer from its own
pool on key 2: Thunder Clap, Consecration, Multi-Shot, Blade Flurry, Holy Nova, Chain Lightning,
Arcane Explosion, Rain of Fire, Hurricane. Rank 1, no supports: it clears a white group, it does
not trivialise a champion. Existing saves keep their skills.

**Skill tomes at Arcanist Lyra** (`town::tome_stock`, `tome_price`). With skills at a 1% drop, a
build idea could wait whole maps for its skill. Lyra's screen now has a second shelf: up to four
skills from the hero's own class spellbook that are not slotted or in the bag, rotating with the
tier, rank 1, `200 + 40 x (tier - 1)` gold (about two thirds of a Normal Elwynn clear). A tome
goes straight to a free skill slot, else the bag; a full hero is told and not charged. Drops
still matter: they are the only source of off-class skills, duplicates study ranks, and a found
skill saves a tome's gold.

**Two champion affixes that change the fight** (`enemies::VOLATILE`, `VAMPIRIC`). The five old
affixes only moved numbers. **Volatile** packs burst a moment after each dies (1.2 s warning
circle, 3.5 yd, twice their hit): melee heroes learn to step off the corpses, and a chain of
kills becomes a field of circles. **Vampiric** packs heal 4% of their life with every blow that
lands: kiting or bursting beats trading hits. The wake banner names the counter ("Volatile
champions: they explode on death: step away from the corpses!") and the death recap explains it.

## 11. Next Designs (2026-12-02, after the second balance round; not built)

These follow from the owner's playtest notes: power came too fast, loot was noise, gold meant
nothing. Chapter 10 fixed the numbers; chapter 11 is about giving each run something to *aim at*
beyond "clear the road".

### 11.1 Map Objectives  **[shipped, first version]** (`objectives.rs`)

**Why.** A road is a straight line of groups and a boss. PoE's map objectives and Diablo's bounties
give a run a second goal that changes *how* you play it, not only how long.

**Rules.** Each map run rolls one objective when it opens (shown in the Map Device row before
travel and in the road header under the area level):

| Objective | Condition | Reward on success |
|---|---|---|
| **Champion Hunt** | kill every champion pack on the road (count shown, e.g. 3/5) | one crafting orb of choice |
| **Untouchable** | reach the boss without dying | +50% boss gold, one extra gear roll at +1 rarity |
| **Swift Clear** | boss down within par time (par = groups x 6 s) | a Gemcutter's polish voucher (free Polish) |
| **Shrine Pilgrim** | take every shrine on the road | +1 star progress toward the atlas |
| **No Potions** | never drink | a guaranteed reagent and +25% magic find on the boss |

The objective is optional and never blocks the exit portal. Failing it is silent until the boss
dies ("Objective failed: Untouchable"). Torment rolls two objectives. **Design guard:** rewards
are *things* (orbs, polish, a roll), not raw XP, so they cannot undo the chapter-10 curve.

**As built (first version).** Five objectives, rolled when the Map Device opens a map: Champion
Hunt (8 champions; the count includes Volatile/Vampiric), Untouchable (no death on the map),
Swift Clear (par = 1 min + 4 s per group, so ~6 min on Normal Elwynn), Shrine Pilgrim (every
shrine), Teetotal (never drink). Rewards: Hunt a random orb; Untouchable an Orb of Ascension and
half the boss's gold; Swift an Orb of Reforging and half the boss's gold; Pilgrim an Orb of
Imbuing; Teetotal the boss's gold again. The road header's second line reads "Objective:
Champion Hunt 3/8" (or "Swift Clear 2:10 / 6:20"), with "(failed)" as soon as it breaks. The result
settles the moment the boss falls and is announced after the boss's banner. Each map row of the
Map Device names the objective it offers and its reward ("Objective: Swift Clear (kill the boss
within par time) for an Orb of Reforging and half the boss's gold"); the offer is fixed per map
until the hero next comes home, so a reroll costs a town trip. Torment maps offer a **second, different objective** on the same
row; the header reads "Objectives: Champion Hunt 3/8  +  Teetotal", each one breaks and pays on its
own, and the boss banner reports both. Not saved: an objective lives
for the map session (like the road itself).

### 11.2 A Pinnacle Fight for Torment  **[shipped, first version]** (`boss_twists::pinnacle_*`)

**Why.** Torment repeats forever; it needs a summit. Diablo's Uber bosses: a fight you build a
character *for*.

**Rules.** Clearing Silithus in Hell grants a **Pinnacle Key** (an orb-like pickup). Using it at the
Map Device opens a short arena road in Gurubashi Arena: no packs, one boss carrying **all six
twists** in sequence (a phase per 1/6 of its life: Pack Leader adds -> bombs -> mend -> Venom ->
eruption -> burrow), Hell telegraph speeds, area level = Torment I + 5. It drops two of the six
signature uniques (one chosen by the map order of the phase you finished fastest) and a **Pinnacle
trophy** line on the character sheet. One key per Hell Silithus clear; keys stack.

**As built (first version).** Every boss kill on Silithus in Hell or a Torment cycle leaves a
Pinnacle Key (`Run::pinnacle_keys`, saved with the wins as `pinnacle	keys	wins`); the result banner
says so. The Map Device has a **Pinnacle: the Twisted Champion** row (dim until a key is held)
that spends a key and opens Gurubashi Arena at **tier 24** (Torment I's top tier; area level ~82)
with **no packs and no objective**: the road leads straight to the boss. The boss runs one twist per
sixth of its life, in campaign order, with Hell's shorter telegraphs and doubled waves, and a
banner at each shift ("The Pinnacle shifts: Venom!"). Its Pack Leader phase calls once at 92% and
its Burrow phase burrows at 15/10/5%, so both land inside their own sixth. The kill drops two
signature uniques picked from any map's set (plus the arena's own 25% signature roll) and counts a
win (shown on the device row). Leaving the arena by recall, death or another map forfeits it,
including the way back. Each phase is timed from the boss's first aggro (`Run::pinnacle_best`); the
first of the two drops comes from the set of the map whose twist was beaten fastest, and the kill
banner says which ("Fastest phase: Venom (14 s), so one treasure is Gurubashi Arena's."), so a build
can aim at a set. Not yet: a sheet trophy line.

### 11.3 Loot Feel: beams, sounds, the right amount of fanfare  **[building]** (pickup memory shipped)

**Why.** Fewer drops (chapter 10) means each good one must *feel* like an event, or the game
gets quieter without getting better.

**Rules.**
- **Beams.** Epic drops get a thin vertical light (a reused spell visual, the area object path the
  boss pools use, radius 0.3 yd); uniques a gold one; a T1 affix a short white flash. Nothing for
  white/green/Rare. *Built as 13.7, with set and skill beams added and a plain mesh instead
  of a spell visual (a spell's look cannot be checked without a window).*
- **Sounds.** A distinct clink per class: Rare (soft), Epic (bell), unique (choir), gem (glass).
  The engine's sound kit already plays WoW UI sounds; use existing `Sound\Interface\*` entries.
- **Drop banner discipline.** Only uniques and boss signature drops get the screen banner. Epic drops
  name themselves through the beam and the label; everything else is quiet.
- **Pickup memory.** The last 8 notable pickups (Rare+) list on the character sheet with where they
  dropped ("Westfall T2, champion"), so a good find has a story.

**As built (pickup memory).** `Run::recent` keeps the last eight notable pickups (Rare-and-up gear,
every skill and gem) with their map and tier, newest first, in their item colour; the Collection
card (`U`) lists them under "Recent finds". Session-only, not saved. Sounds wait on the engine: the
sound kit (`sound::kit`) is private to the upstream `sound` module, so playing a UI sound from the
mod needs a small upstream visibility change. Beams need one look in a window to tune.

### 11.4 The Collection: uniques log and boss trophies  **[shipped, first version]** (`collection.rs`)

**Why.** 18 uniques plus six signature sets are a collection; nothing tells the player which ones
they have seen. A log turns "another drop" into "the one I was missing".

**Rules.** A **Collection** tab on the character screen: every unique as a dimmed icon until first
found (then lit, with the date, map and tier). Bosses list the tiers they fell at. Completing a
map's signature set (both its uniques found) grants +1% magic find, account-wide (all class saves:
stored in a shared `survivors-collection.txt`). Completion counter in the header ("Uniques 7/18").

**As built (first version).** Not a sheet tab but a see-through card on `U` (like the controls
card on `H`, it does not pause): a header "Collection: 7/36 uniques, 1/6 sets (+1% magic find)",
then each map boss's three signature uniques (found ones in gold with "Westfall T2", missing ones
as "???"), then the other uniques found anywhere. A first find adds "new in your Collection (U)"
to the pickup banner. The log is `survivors-collection.txt` beside the class saves, shared by every
class, written on each new find and never before it has been read. Finished sets feed
`Run::collection_mf` into `Run::stats`. Each new find is stamped with the day (UTC), so the card
reads "Thunderfury  (Westfall T2, 2026-12-02)"; finds logged before this keep their old place text.
Not yet: the tiers each boss fell at.

### 11.5 Order of work

1. 11.3 beams and sounds (small, cosmetic, needs one look in a window to tune).
2. 11.1 objectives (data plus a header line; unit-testable conditions).
3. 11.4 collection (save format plus one sheet tab).
4. 11.2 pinnacle (reuses the twists; needs objectives' "run state" plumbing first).

### 8.10 (fourth growth) The tree past 1,500 nodes  **[shipped]** (`tree.rs`)

**Why.** The owner asked for a tree "many many times" bigger. The third growth reached ~980 nodes
against a 1,024-node save mask; a PoE-sized tree needs room to wander, and the late game (Nightmare,
Hell, Torment: levels 40-90) needs somewhere for 60+ more points to go.

**Shape.** Each wing (Strength left, Agility right, Intelligence bottom) gains:
- **Ring 6**: nine cluster wheels at radius 1,850, 12 degrees apart, each fed by the nearest
  ring-5 wheel. Themes widen the wing's identity with stats the inner rings barely touched:
  Strength gets Fortify, Thorns and Life Leech wheels; Agility gets Reach and Magic Find;
  Intelligence gets Haste, Regen and Fortify (a caster's defence).
- **Ring 7**: eleven wheels at radius 2,100, 10 degrees apart, fed by ring 6: the strongest
  notables (an attribute wheel worth +24, element wheels at +32%, Boss Damage and Life on Kill).
- **An apex keystone** at the very tip (radius 2,330), reached through ring 7's middle wheels:
  - *Avatar of War* (+40 damage, +25% area, +10% fortify; price -15% speed, -10% haste)
  - *Thousand Cuts* (+25% double hit, +20% haste, +5% crit; price -15 flat damage)
  - *Archmage's Ascension* (+40% spell amp, +1 to all skills, +15% area; price -20% life)
- **Hybrid** seams gain rings 4 and 5 (Warden's Vigil and Shadow and Blade between Strength and
  Agility, Shaman's Fury and Elemental Mastery between Agility and Intelligence, Crusader's Zeal
  and Ashbringer's Oath between Intelligence and Strength).

New minor names for the new stats: Steadfast (fortify), Spiked (thorns), Fortune (magic find),
Carrion (life on kill), Long Arm (reach), Giantslayer (boss damage).

**Engineering.** 63 wheels of 8 nodes plus 3 keystones (~530 nodes) appended after every existing
node, so saved allocations keep their indices. `TREE_WORDS` 16 -> 32 (2,048 nodes; older saves
with fewer words still load), canvas 3,500 -> 4,900 px (`CENTER` 2,450). The existing tests now
guard the bigger tree: no two nodes closer than their radii plus the gap, every node reachable
from the Origin, every keystone with a bonus and a price, the count at 1,400 or more.

**Untangled links (the owner's "nodes go over each other").** The no-overlap test only kept
*nodes* apart. Drawing the whole tree offline (an ignored test, `dump_tree_layout`, writes every
node and link) showed what still looked broken: 99 links drawn straight across nodes they did not
join (mostly hub-to-hub links between chained wheels running over the next ring) and 191 pairs of
crossing links (wheels left from the far side of their own ring, and knots in the core). Two passes
now run after the relaxation:
- `route_through`: a link drawn across a node joins it (`a-b` becomes `a-i-b`). The picture does not
  change; the rules now match it.
- `untangle`: a link that crosses others slides one end to a node at most two links away when that
  crosses fewer links and runs over no node, so everything stays reachable and each wheel is left
  from the side facing its next wheel.
Result: 0 links across nodes, 0 crossing pairs (both now unit tests), 1,917 links. Saved
allocations load unchanged; a node taken under the old wiring keeps its bonus even if it now hangs
off a different neighbour (Brother Sammuel's refund resets it cleanly). A few near-parallel links
still run close together beside the core keystones.

## 12. Tier Sets (Diablo's green sets in WoW's tier-1 clothes)

### 12.1 Nine class sets  **[shipped, first version]** (`sets.rs`)

**Why.** Uniques give one slot a story; rares give a puzzle. Nothing yet asks the player to
*assemble* something over many maps. Diablo II's set items and WoW's raid tiers are the most
remembered loot in either game because a set is a long-term goal you can see filling in: "two of
four Arcanist pieces, the bonus is live, two to go". They also give a slot choice real weight:
wearing the fourth piece means giving up a Rare with a T1 affix in that slot.

**Rules.**
- **One set per class, named after WoW's tier 1** (Molten Core): Battlegear of Might (Warrior),
  Lawbringer Armor (Paladin), Giantstalker Armor (Hunter), Nightslayer Armor (Rogue), Vestments of
  Prophecy (Priest), The Earthfury (Shaman), Arcanist Regalia (Mage), Felheart Raiment (Warlock),
  Cenarion Raiment (Druid).
- **Four pieces each: Head, Chest, Hands, Feet**, named the WoW way ("Arcanist Crown", "Gauntlets
  of Might", "Nightslayer Boots"). Weapon and Ring stay free for uniques and rares, so a full set
  still leaves two slots of build choice.
- **Each piece** carries two fixed bonuses, picked by slot and the set's main attribute: Head =
  attribute + life, Chest = life + armour (cloth: spell damage), Hands = cast speed + crit, Feet =
  move speed + attribute. They scale with item level like a unique's, so a Torment piece outgrows a
  Normal one, and a piece found early is worth replacing later.
- **The set bonus** is the point: a **(2)** bonus about the size of a tree notable, and a **(4)**
  bonus as strong as a keystone **without a price**: that is what the four slots cost. Each one
  pushes the class's signature: Might is a melee brawler (area, physical damage, life on kill),
  Giantstalker a volley archer (+1 projectile), Nightslayer a crit dodger, Arcanist +1 to all
  skills with fire and frost, Felheart a leeching shadow caster, and so on (table in `sets.rs`).
- **Look.** Pieces are uniques in the game's sense (orange name, fixed power: the forge, the bench
  and Augment refuse them) and wear the set's armour type on the 3D hero: plate for Might and
  Lawbringer, mail for Giantstalker and Earthfury, leather for Nightslayer and Cenarion, cloth for
  the three casters.
- **Tooltip.** Under the piece's bonuses, in green: the set name and count "Arcanist Regalia
  (2/4)", the four piece names (worn in green, missing in grey), then "(2) +15% spell damage, +15%
  frost damage" and "(4) ..." lit when active, grey when not. The bag comparison works as for any
  gear.
- **Drops.** 1.5% of gear drops become a set piece (12% for bosses), raised by magic find like
  uniques. Three in four are your own class's set; the rest any class (stash them for a reroll).
  **Smart loot:** an own-class drop picks a piece you do not wear or carry 70% of the time, so a set
  completes in roughly 15-25 maps instead of a coupon-collector grind. The drop banner reads
  "A set piece drops: Arcanist Gloves (Arcanist Regalia)!".
- **Collection.** Set pieces are logged with the uniques (the `U` card gets a "Tier sets" line:
  pieces found per set).
- **Not in this version.** Set pieces at the gamble table, a sixth "Tier 2" set per class, and
  pieces showing their own WoW model (they use the armour type's existing looks).

**Design guard.** The (4) bonus must never beat four Rares with T1 affixes by itself in raw
numbers; it wins by *focus* (all of it for one damage type or one mechanic). The unit test checks
that every set has four distinct slots, every bonus is positive, and the smart-loot pick never
returns a piece the hero already holds while one is missing.

**As built.** `sets::SETS` holds the nine sets; a piece is a `Rarity::Legendary` item whose name
`sets::set_of` recognises, so saves, labels, the loot filter, auto-salvage and the forge's refusal
all work unchanged. Piece bonuses scale through `items::unique_value` (the same rule as uniques).
`Run::stats` adds `sets::bonuses(&inv.gear)` after the gear. The drop roll sits right after the
unique roll in `items::drop_items` (1.5% / 12% bosses, times 1 + magic find); the smart-loot
check looks at worn and bag items (not the stash). The F1 dev panel has **+Class Set** (all four
pieces of the hero's class at its level) for trying the bonuses. Not seen in a window yet: the
tooltip block and the hero's look in each armour type.

### 12.2 Transmuting off-class pieces  **[shipped, first version]** (`sets::transmute`, forge)

**Why.** A quarter of set drops belong to other classes. Without a use they are vendor trash that
looks exciting for one second, which teaches the player to ignore the green banner. Diablo's
Horadric Cube and PoE's vendor recipes turn that dead loot into progress.

**Rules.** At Smith Argus, put another class's set piece on the anvil. If the bag holds a second
off-class piece, a green **Transmute** button trades both, plus gold (100 + 10 x item level), for
one piece of the hero's own set: a piece the hero neither wears nor carries if any is missing, else
any piece. The new piece takes the better item level of the two given up and lands in the anvil's
bag slot. Own-class pieces are never eaten, and nothing happens without a partner (the button
says what is missing). Two off-class drops are worth one own-class piece, so the off-class share
roughly doubles a set's speed without making the own-class drops pointless.

**Not yet.** Choosing which piece to receive (a fair price would be three pieces), and
transmuting stash items without moving them to the bag.

## 13. An expert review (2026-12-03): feel, clarity, onboarding

The game now has more systems than most indie ARPGs: maps in cycles, objectives, twists, a
Pinnacle, three orbs, a bench, gem quality, sets, a 1,500-node tree, a Collection. This chapter
steps back and reviews it through five lenses, using the auto-run screenshots and the code. The
rule for the work that follows: **depth is done; now make what exists readable, felt and learnable.**

### 13.1 Findings by lens

**Game designer (the loop).** The loop is right (town -> map -> packs -> boss -> loot -> craft ->
harder map) and every layer has a reason. The risk has moved from "too shallow" to "too much to
learn at once": a new character meets gold, three orbs, gems with quality, sockets, triggers,
the bench, sets, objectives and the atlas within an hour, with nothing in the game saying which
matters now. PoE survives this with a wiki; two brothers playing locally will not open one.

**UX designer (feedback and clarity).**
- *A monster's health is invisible.* Only the hero and the road boss have bars. In an ARPG the
  player reads the pack by its bars: which one is nearly dead, whether a hit landed, whether the
  champion is worth the time. Without them, damage feels like guesswork.
- *Messages overwrite each other.* `Run::banner` holds one message; a boss kill, its unique drop
  and the objective result arrive within a second, and the earlier ones vanish unread.
- *The banner covers the fight.* 30 px gold text with no backing, full width, a fifth of the way
  down the screen: over Westfall's yellow grass it is both hard to read and in the way.
- *Danger is silent.* Losing half the health bar to one hit looks the same as a scratch; low
  health has no warning outside the small bar under the hero.

**Visual artist (the picture).** The default camera sits 30 yd away at 61 degrees: the hero is
about 40 px tall at 1080p, and grey wolves on gold Westfall grass read as texture. ARPGs frame the
hero at roughly a tenth of the screen height with a slightly lower angle. (Zoom already exists;
the default is the decision. Proposed: 24 yd at 56 degrees, for the owner to try before it is
changed, see 13.3. Now an option: Far, Mid or Close in the pause menu, 13.12.) The town and road shots show strong WoW art; the UI on top of it is plain
text with `|` separators and no backing, which looks unfinished next to the art.

**Game methodology (how we know).** Almost everything since item 40 is "unit-tested, not seen in
a window". Unit tests prove rules, not feel. One approved auto run that visits every screen and
saves a picture of each would verify a dozen features at once (13.6).

### 13.2 Monster health bars  **[shipped, first version]** (`foebars.rs`)
- A bar appears over a monster **the first time it takes damage** (a sleeping pack shows none, so
  the road stays clean) and goes when it dies. 46 x 5 px, dark backing, red fill.
- A **trailing white "chip"** shows the last hit: it sits at the old value for 0.25 s, then slides
  down to the new one. Big hits read as big without numbers.
- Champions' bars have a blue edge, elites and bosses an orange one, matching their labels.
  The road's area boss keeps its big top bar and gets no small one.
- At most 40 bars (nearest first); off-screen ones hide. Placed just under the name label.

### 13.3 Banners that do not get lost  **[shipped, first version]** (`feel::banner_trail`)
- The current message keeps its place but drops to 22 px on a dark backing that hugs the text.
- When a new message replaces one still on screen, the old one moves into a **trail** of up to two
  smaller, dimmer lines under it for 3 s. Nothing important is overwritten unread, and nothing
  changes for the systems that wait for a free banner.
- Camera (proposal, not built): default 24 yd and 56 degrees. One constant each in `hero.rs`.

### 13.4 Danger you can feel  **[shipped, first version]** (`feel::danger_vignette`)
- **Low-health vignette.** Below 35% health a red edge closes in from the screen's borders,
  stronger as health falls, pulsing faster below 20%. Not in town.
- **Heavy-hit flash.** A hit that takes 12% of maximum health or more flashes the edge red for
  0.35 s, so a boss slam is felt even when the hero survives it comfortably.

### 13.5 First-time tips (progressive disclosure)  **[shipped, first version]** (`tips.rs`)
Each system explains itself the first time it matters, once per player (a shared
`survivors-tips.txt`): the first orb ("Orbs pay for Smith Argus's crafts instead of gold"), the
first gem, the first set piece, the first unspent passive point ("P opens the tree"), the first
death, the first Map Device visit, the first unique. One line in a tip box above the hotbar for
eight seconds with a key hint; never more than one tip at a time, and none during a boss fight.

*As built.* Thirteen tips (`tips::TIPS`): town, road keys, passive point, low health (Shift+1),
support gem, item comparison, orb, unique, set piece, Map Device, forge, zone map (after 90 s on a
road) and death. Each shows for 9 s in a gold-edged box 140 px above the screen's bottom, with
"H shows every key" under it; the queue waits during the road boss's fight and while the game is
paused, levelling or in the dev panel. The box draws over modal screens, so the device and forge
tips appear inside them. Shown keys go to `survivors-tips.txt` (one per line, shared by every class;
delete the file to see them all again).

### 13.6 The screenshot tour  **[built, not run yet]** (`auto.rs`, `tour-mod.ps1`)
`WOW_SURVIVORS_TOUR=1` makes auto mode open, photograph and close every screen in turn (character,
tree, zone map, Map Device, forge, shops, Collection, potion belt tooltip) and a staged fight (a
pack with bars, a low-health moment, a slam). One run, with the owner's OK, then verifies the UI
of chapters 8-13 from the pictures.

*As built.* After the usual town shots (town, gems, inventory, tree, loot) the tour opens and
photographs, in order: `help` (H card), `collection` (U card), `merchant`, `stash`, `forge` (a Rare
on the anvil), `device` (the Map Device), `townmap` (M), `admin` (F1). On the road, after `road`:
`bars` (three hurt monsters), `danger` (health held at 15% under god mode for a second, then put
back), `banners` (three banners 0.4 s apart, to show the trail), `roadmap`, `boss` (a boss called
beside the hero, awake) and `slam` (mid wind-up). A step that cannot be staged in time is logged as
skipped and the tour moves on; the log ends with "tour done". The first-time tips for the town,
road, device, forge and low health should appear in those pictures too. `tour-mod.ps1` runs it in
a throwaway copy of the settings (the owner's saves and tips are never touched) and opens the folder
of pictures at the end. Not in the tour: the potion belt's tooltip (needs a hover).

### 13.7 Loot beams: a good drop is seen before it is read  **[shipped, first version]** (`beams.rs`)

**Why.** Chapter 10 cut drops hard, so a good one is rare, and its label (11 px text) is easy to
miss mid-fight: behind a tree, off to the side of a blob of 14, under a banner. Every ARPG that gets
loot right (PoE's beams, Diablo's pillars, Last Epoch's) makes the best drops visible from across
the screen and stays quiet about the rest. The eye should go to a beam the way it goes to a boss.

**Who gets a beam** (gear and skills only; the loot filter never hides any of these):

| drop | colour | height |
|---|---|---|
| unique | legendary orange | 9 yd |
| tier-set piece | set green | 9 yd |
| Epic | epic purple | 6.5 yd |
| skill (any skill book) | skill cyan, as its label | 3.5 yd |
| Rare with a T1 affix | white | 3.5 yd |

White, green and plain Rare gear and support gems get none: their labels are enough, and a road
full of beams is a road with none.

**Look.**
- A thin open tube, 0.22 yd across, drawn additively (it adds light, like a spell effect),
  brightest just above the ground and fading to nothing at its top, so it reads as light rising,
  not as a pole.
- It **rises out of the ground** over 0.3 s when the item lands (eased out): a small moment that
  says "something happened here".
- It **breathes**: brightness swings between 75% and 100% about every 1.4 s; every beam of a kind
  breathes together, so a field of them looks calm, not busy.
- Unlit and casting no shadow: it reads the same in Duskwood's night as at noon in Westfall.

**Rules.**
- The beam stands while the item lies there and goes the moment the item starts flying to the hero,
  so it never trails the pickup.
- At most 24 beams; a 25th drop still has its label.
- Beams belong to the run: a new run or a map change clears them with the items.

**Minimap.** The same drops show on the top-right minimap as diamonds in the beam's colour, drawn
over the red enemy dots. A drop beyond the minimap's view (up to three view radii away) sits on the
rim in its direction, so a unique that fell behind the hero during a blob fight still calls.

**Not now.** Sounds (the engine's sound kit is private to its crate).

*As built.* One shared tube mesh (10 sides, three rings with opacity 0.55, 1.0, 0.0 from foot to
top) and one unlit, blended material per kind with 75% peak opacity; the breath rebuilds the five
materials only when it moves a 1/32 step. Tuning knobs at the top of `beams.rs`: `RADIUS`,
`RISE_SECS`, `MAX_BEAMS`, `BREATH_HZ`, `PEAK_ALPHA`, and `BeamKind::height`. Unit-tested (who gets
a beam, the rise and breath curves); not yet seen in a window.

**How to check.** The screenshot tour's `loot` picture drops a unique and an Epic beside the hero in
town: an orange and a purple beam should stand over them.

### 13.8 The header plate: the top of the screen reads at a glance  **[shipped, first version]** (`hud.rs`)

**Why.** The road header is one 22 px white line: `Elwynn Forest T3 (Swift, Brutal)  |  Area lv 5
(XP -25%)  |  Packs: 3/40  |  Boss: 120 yd NE`, with the objective on a second line at the same size,
straight on the world. Everything weighs the same, so nothing is found quickly, and the pipes look
like debug output next to WoW's art. A player looks up for one of three things: *where am I and
how hard is it*, *how far is the boss*, *how is my objective going*. The plate answers each on its
own line, biggest first.

**Layout** (top centre, the existing column; the level/kills/gold line stays under it):
1. **Title**, 20 px: the zone in warm white, then `·  T3` in gold. In town: `Goldshire` and
   `·  Town` in soft green. After the boss: unchanged (the status line says it).
2. **Modifiers**, 13 px orange, only when the map has any: `Swift · Brutal · Corrupted`.
3. **Status**, 13 px light grey: `Area lv 5 (XP -25%)  ·  Packs 3/40  ·  Boss 120 yd NE`. After the
   boss: `Boss slain! The exit portal is open.` in green. Empty in town.
4. **Objective**, 13 px pale gold, when the map has one (both, joined by `+`, in Torment).

**Plate.** A dark translucent backing (62% black-brown, like the banner's), a 1 px muted gold edge,
6 px rounded corners and 12 x 5 px padding: the WoW tooltip look, so it belongs to the art. It hugs
its text; in town it shrinks to the title.

**Separators.** ` · ` (a middle dot, in the WoW font) instead of `|` everywhere in the header.

**Rules.** The header is written only when its text changes (as today). Nothing else reads it.

*As built.* `TimerText` holds the title; four `TextSpan` children (`hud::HeaderPart`) carry the
tier, modifiers, status and objective in their own size and colour, filled from `HeaderParts` by
`header_span` (unit-tested). The plate is the header column's own node, so the level, kills and gold
line sits inside it too. Not seen in a window yet: if the middle dot is missing from the WoW font
it shows as a box, and the fix is one string.

### 13.9 Impact: screen shake and the kill moment  **[shipped, first version]** (`feel::impact`)

**Why.** 13.4 made danger visible; impact still has no weight. A boss slam that lands beside the
hero, a 30% hit, the road boss finally falling: all three look like any other frame. Action games
sell weight with two cheap tools, both used sparingly: a short **camera shake** for force, and a
brief **slow-down** for a moment that matters. Overused, both are noise; tied to a handful of big
events, they make those events land.

**Shake model** (the "trauma" model from Squirrel Eiserloh's GDC talk on camera juice):
- A trauma value from 0 to 1. Events add to it (capped at 1); it drains at 1.4 per second.
- The shake is trauma squared, so small events barely register and big ones clearly do.
- It moves the camera up to 0.35 yd sideways and 0.25 yd up/down and rolls it up to 0.8 degrees,
  along smooth curves (sums of sines at unrelated rates, about 4-5 shakes a second), never random
  per-frame jitter, which reads as a bug.
- Only while playing on a road; never in town, menus or modal screens.

**What shakes, and how hard** (added trauma):

| event | trauma |
|---|---|
| a hit taking 12% of maximum health | 0.30, rising to 0.70 for a 40% hit |
| a slam landing within 14 yd (hit or dodged: the ground shakes) | 0.25 at 14 yd to 0.55 at the hero's feet |
| an elite leader or called boss dies | 0.30 |
| the road boss dies | 0.80, and the kill moment |

**The kill moment.** When the road boss dies, the game runs at 30% speed for 0.35 s of real time,
then eases back to full speed over the next 0.45 s. The death animation, the loot burst and the
banner all play inside it. Only for the road boss (once per map), so it stays special.

**Rules.** The shake is added after the camera is placed each frame and never fed back, so it
cannot drift the camera. The slow-down uses the game clock's speed only, so pausing still pauses
and a screen opened during it does not stay slow. One constant, `SHAKE_SCALE`, scales all shake
(0 turns it off) for players who dislike it.

*As built.* `feel::impact` runs right after `hero::place_camera` inside the input stage, so health
bars and labels project from the shaken view. Slams are detected as a wind-up running out, leaders
as an elite or called boss turning dead, the road boss by `Run::road_boss_slain` turning true.
The curves are unit-tested (hit and slam trauma, bounded smooth shake, the kill moment ending at
exactly full speed); the feel itself needs a window. Tuning knobs at the top of the impact block in
`feel.rs`. Also in this pass: the `H` card gained `G` (colour grading) and the map's Enter.

### 13.10 The Map Device as an atlas: scan on the left, read on the right  **[shipped, first version]** (`waypoint.rs`)

**Why.** The owner asked for the portal to open "an aesthetic menu". The device works, but it is a
660 px column of rows, each with five lines of 11.5 px grey text (tier, modifiers, area level,
item level, stars, status, boss, treasure, objective): over forty lines of equal weight. Choosing a
map is two questions asked in order: *which maps can I run* (a scan) and *what is this one like*
(a read). One list cannot serve both. PoE's atlas, Diablo's map table and every good level-select
split them: a compact list to scan, a detail card for the one under the cursor.

**Layout** (one panel, about 780 px wide):
- **Header.** "Map Device" in arcane blue, the atlas summary right beside it ("12 stars:
  +12 passive points, +12% magic find"), and the one-line rule under it.
- **Return row** (when the hero left a road) and the **cycle tabs**, full width, as today.
- **Left, the list** (270 px): one compact row per map: `2. Westfall` (state-coloured) over
  `Tier 8 · Nightmare`, with **three star pips** (gold when earned, hollow when not) and a status
  word on the right (Cleared green, Open gold, Locked red). The focused map's row has a gold edge.
  Under the maps: the Pinnacle row and the Corrupt toggle, compact the same way.
- **Right, the detail card** for the focused map:
  1. The zone name, 24 px, coloured by state; `Map 2 of 6 · Nightmare · Tier 8` under it; the status
     in words ("Cleared", "Open: the next map to clear", "Locked: clear Tier 7 first").
  2. **Modifier chips**: each modifier as a small orange pill; "No modifiers" as a grey one; a red
     "Corrupted: +1 modifier" pill while the toggle is on.
  3. **Three fact blocks**: AREA LEVEL / ITEM LEVEL / STARS, small grey caption over a big number.
  4. **Boss**: each twist's name in white with its one-line description under it.
  5. **Treasure**: the boss's three signature uniques, each with its icon (32 px, orange edge) and
     name; one already in the Collection says "found" in green, the rest are dimmed: a reason to go.
  6. **Objective**: name, what to do, and the reward in green; Torment's second objective under it.
  7. A footer hint: "Click the map to travel." (or what unlocks it).
- **Focus.** Hovering a row focuses it. When the device opens, the focus starts on the next map
  to clear (the first open, uncleared one), so the card shows the obvious choice before any mouse
  move. Hovering the Pinnacle row shows its own card (tier, keys, wins, how it works).
- **Footer.** Close (Esc or E), as today.

**Rules.** One click on an open map still travels at once (no extra confirm step: the card has
already been read on hover). Locked rows stay hoverable, so a player can read what is coming. The
panel rebuilds only when its contents or the focus change. Everything the old rows said is still
said, once, in the card.

*As built.* `DeviceState::focus` holds the card's map (`PINNACLE_FOCUS` for the Pinnacle);
`waypoint_hover` sets it, `default_focus` picks the next map to clear when the device opens
(unit-tested), and the build stamp includes it and the Collection's version. `map_row`, `map_card`
and `pinnacle_card` draw the list and the cards; treasure icons come from `items::unique_icon`. The
panel is 820 px wide with a 270 px list. Not seen in a window yet: the tour's `device` picture
will show it.

### 13.11 The loot fountain: drops burst out and spread  **[shipped, first version]** (`items::fly_loot`)

**Why.** Drops appear in place, at fixed offsets of 0.8-2.2 yd around the corpse. Two problems:
- **No moment.** An item just *is there*; the kill that earned it has no payoff beat. Every loot
  game since Diablo throws the loot: it pops out, arcs and lands with a little bounce, and the eye
  follows it.
- **Pile-ups.** A boss drops gear, a support gem, a skill and maybe its signature unique within
  1.6 yd of one point: their labels overlap and the sacks clip into each other, so the best drop
  of the map is the hardest to read.

**Rules.**
- Each drop **flies from the corpse to its own landing spot**: a parabola peaking 1.6 yd up (2.2
  for Epic, 2.6 for unique and set pieces, so the good ones fly higher), spinning as it goes.
- Flight takes 0.42-0.63 s (staggered per item), so a boss's drops come out as a short burst
  rather than one blob.
- **Landing spots sit on two rings** around the corpse: six slots 60 degrees apart at 1.5 yd, the
  next six at 2.4 yd turned 37 degrees, and so on. Any six drops in a row (a boss's whole burst)
  land at least 1.17 yd apart, so sacks never clip and labels separate.
- The spot drops to the ground under it (when the ground is within 2 yd of the corpse's height,
  so a drop by a ledge never falls off it).
- **While in flight** an item cannot be picked up, has no label and no beam: the label appears and
  the beam rises as it lands, which is the moment the player's eye arrives.
- The arc runs on game time: pausing freezes it; nothing else about drops changes (chances, the
  loot filter, auto-salvage).

*As built.* `spawn_ground` adds a `LootArc` to every ground item (so the dev panel's and the tour's
drops fly too); `fly_loot` moves it and removes the arc on landing. `collect_items`, `loot_labels`
and `loot_beams` skip items that still have one. `landing_offset` and `arc_point` are unit-tested
(any six drops in a row land 1.17 yd or more apart). Not seen in a window yet.

### 13.12 Options: the player tunes the feel  **[shipped, first version]** (`options.rs`)

**Why.** Chapter 13 added feel that is a matter of taste (shake, beams, tips) and left one open
question for the owner, the camera's default distance. Taste belongs to the player, not to a
constant in the code: a brother who gets motion-sick from shake, or who wants the hero bigger on
screen, should change it in two clicks and have it stick.

**Where.** The pause menu (`Esc`) gains an **Options** panel to the right of its buttons: a small
gold-edged card, one row per option. Clicking a row cycles its value; the row reads
`Camera: Mid` and so on. Saved at once to `survivors-options.txt` beside the saves (shared by every
class), read at start.

**The options.**

| option | values | what it does |
|---|---|---|
| Camera | **Far** (30 yd, 61 degrees, today's), Mid (26 yd, 58 degrees), Close (22 yd, 55 degrees) | sets the camera's distance and angle now; `C` locks back to that angle; the wheel still zooms freely from there |
| Screen shake | **Full**, Low (half), Off | scales the impact shake of 13.9 (the kill moment's slow-down stays) |
| Tips | **On**, Off | Off holds every first-time tip of 13.5 (none are marked seen, so turning them on again resumes) |
| Loot beams | **On**, Off | Off removes the light columns of 13.7 and their minimap diamonds; labels stay |

Defaults (bold) are today's behaviour, so nothing changes until the player chooses.

**Rules.** Options never touch a save or a run; a missing or broken options file means defaults.
The panel shows only while paused.

*As built.* `options::Options` (resource) with `options_panel` drawing the card at the screen's
right while paused; `CamRig::base_pitch` is the angle `C` locks to; `feel::impact`, `tips::tips`
and `beams::loot_beams` read it. Encode/decode and cycling are unit-tested. The screenshot tour
now also photographs the pause screen (`pause`). This settles 13.1's camera question: the owner
picks Far, Mid or Close in game.
