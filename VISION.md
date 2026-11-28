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

### 8.4 Real WoW Towns as Hubs  **[designed]**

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

### 8.5 Waypoint Portal Menu  **[designed]**

**Why.** Today the Map Portal sends you to *the* road of the current zone. A waypoint menu turns the
portal into a world hub and makes the six zones feel like one game.

**Menu.** Pressing `E` at the portal opens a parchment panel, *"Waypoints"*: a list of the six
zones, each with its level range, its highest tier reached, its current map modifiers and a small
lock if you have never been there. Below: *"Return to the road"* (§8.6) when a return point exists.
Clicking a zone travels there (loading screen) and drops you in that zone's hub; its own Map
Portal then starts its road. Unlocking: a zone unlocks when you first select it from the title
screen or when the previous zone's boss falls.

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

### 8.7 World Map (`M`)  **[designed]**

**Why.** You asked for openable maps so routes can be planned and new roads proposed. A map also
makes the road legible: where am I, where is the boss, where did I die.

**Map screen.** `M` opens a full-screen map of the current zone built from the client's own minimap
tiles (the same picture `minimap_stitch` makes, assembled live): the traced road drawn as a gold
line, the hub as a banner, the boss as a skull, cleared and uncleared groups as grey and red dots,
the hero as an arrow, the return point as a blue portal. Mouse wheel zooms, drag pans. A legend in
the corner. (Later: a "route note" mode to draw a proposed road and save it to
`mod-layouts/notes/<zone>.txt` for the owner to share ideas.)

### 8.8 Items 2.0: PoE-style Prefixes, Suffixes and Tiers  **[designed]**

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

### 8.9 Shop 2.0  **[designed]**

- Marcus's stock refreshes **every time you return to town** (not only on tier change) and scales with
  your level; 8 slots of gear, 1 guaranteed Rare, 1 "featured" item slightly above your level at a
  premium.
- **Buyback**: the last 6 items you sold can be bought back at their sale price (mis-click insurance).
- **Gamble** by slot: pay to roll a hidden item of a chosen slot; 2% chance of a unique.
- **Sell junk** in one click (all Normal/Magic in the bag), with a confirmation line showing the total.

### 8.10 Passive Tree 2.0  **[building]** (overlap fix and cluster ring shipped)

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
tree went from 181 to 349 nodes. Still to do: masteries and the search box.
