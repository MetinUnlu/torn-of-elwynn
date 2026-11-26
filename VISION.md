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
