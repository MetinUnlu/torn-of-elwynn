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

## The last batch: compiled and tested, not yet in the exe

Update 2026-11-29 evening: the batch below now **compiles with no warnings and all 44 unit tests
pass** (47 after the item bases, masteries and route notes; test binary only, while the owner was playing). The game exe in `target\play\` was **not**
rebuilt, so it does not have these yet. Next session, first run
`cargo build --profile play -p warcraft-survivors` with the game closed, then playtest them.

| Feature | Files | What it does | Test written |
|---|---|---|---|
| Tree second growth (VISION 8.10) | `tree.rs`, `save.rs` | two more wheel rings (7 + 5 per wing, 3 hybrid), six far keystones with prices, 2600 px canvas, `TREE_WORDS = 16` (1024 nodes), ~670 nodes; header buttons light up a stat family (Life, Defence, Crit, ...) | node count >= 640, no overlaps, every keystone has a price |
| Augment / Annul (VISION 8.8) | `items.rs`, `forge.rs` | Smith Argus adds one random affix if there is room, or removes one random ranked affix; gold only | annul a Rare bare, augment back to 3+3 |
| Loot filter (VISION 8.12) | `items.rs`, `combat.rs`, `mod.rs` | every drop gets a label class; `L` cycles Normal / Show all / Strict; hold `Alt` to see everything | label classes and visibility rules |
| Item bases (VISION 8.8) | `items.rs` | each base has its own implicit (Staff spell damage, War Axe crit multiplier, Plate Greaves life instead of speed...); Reforge keeps it | every base through a drop and a Reforge |
| Masteries (VISION 8.10) | `tree.rs`, `hud.rs`, `save.rs` | one per wing; take it once, click again to switch between three effects for free | each exists once, switching moves stats |
| Route notes (VISION 8.7) | `worldmap.rs`, `layout.rs` | on the `M` map: right-click adds a route point, Backspace undoes; saved to `mod-layouts/notes/<zone>.txt` as `road_wp` lines ready to paste into a layout; cursor WoW coordinates shown | pixel, screen and text round trips |
| Atlas (VISION 8.13) | `waypoint.rs`, `mod.rs`, `save.rs` | best boss tier per zone, 3 stars per zone (Tier 3/6/9 bosses), each star +1 passive point and +1% magic find; zones unlock along Elwynn -> Westfall -> Duskwood -> Stranglethorn -> Un'Goro -> Silithus (previous zone's Tier 2 boss) | unlock chain and star counting |

**Playtest note for the atlas:** locking can surprise you. Any zone you have visited stays open, but
a fresh character can only travel to Elwynn (and its own start zone) until Elwynn's Tier 2 boss falls.

## Newest (2026-12-01): one town, a Map Device, road events

- **One town** (owner's call): Goldshire is the only hub; the portal is a **Map Device** listing the
  six zones as maps (tiers 1-6), repeated as Nightmare (7-12) and Hell (13-18). VISION 8.18.
- **Road events**: shrines, Rampage streaks, strongboxes, and boss pools / charge / enrage. VISION
  8.14-8.17.
- **Loot and difficulty follow the map**: item level +2 per tier (bosses +3); monster health,
  damage and roster now scale with the tier instead of minutes played (`enemies::map_clock`).
- **Corrupted maps**: a toggle on the device adds one modifier for +30% magic find. VISION 8.19.
- Loot filter mode and the return point are saved.
- **Map completion**: summary banner and a first-clear bonus. VISION 8.20.
- **Torment**: endless cycles after Hell (Torment I, II, ... six tiers each). VISION 8.21.
- **Tree third growth**: ~980 nodes. VISION 8.10.
- **Signature boss loot**: each map boss has three signature uniques (25% per kill). VISION 8.22.
- **XP scales with tier** (+8% per tier).
- **Potion reagents**: bosses/champions drop reagents that mod a belt potion (Enduring, Ample,
  Concentrated, Seething). VISION 8.11.
- First things to playtest: travel to Westfall through the device and back with `T`; a boss fight
  (are the fire pools and the charge fair?); opening a strongbox.

## Balance pass (2026-12-02, from the owner's first real playtest)

Leveling, drops and gold were far too generous after the density change. VISION chapter 10 and
`balance.rs` now hold the targets and a model test; first thing to check in game: does Elwynn feel
right for a new hero (fewer monsters, 3-4 hits each, ~level 6 by the boss, a handful of items,
a few hundred gold)?

## Second round after the playtest (2026-12-02 evening, all in the exe, 74 tests pass)

None of this has been seen in a game window. A playtest checklist, quickest first (a **New
character** from the pause menu shows the new start; old saves keep their skills, level and gold):

1. **New hero start**: two skills on keys 1 and 2 (the class's single-target skill plus a
   pack-clearer: Mage Arcane Explosion, Hunter Multi-Shot, Warlock Rain of Fire...).
2. **Road header**: "Area lv 2" in Elwynn; at level 6+ it should add "(XP -25%)" and worse.
3. **Auto-salvage**: walk over a white or green piece for a slot you already wear: a banner
   "Salvaged ...: +N gold" and no bag slot used. `L` to "Show all" picks everything up again.
4. **Elwynn boss (Pack Leader)**: two champion adds at 75% and again at 40% life.
5. **Westfall boss (Explosives)**: red circles around you every ~9 s that burst after 2.5 s.
6. **Duskwood boss (Night Terror)**: "mends in the dark" banner every 15 s; hitting it breaks the
   heal ("mending is broken!").
7. **Stranglethorn boss (Venom)**: its blows stack "Venom xN" on the HUD; Shift+1 (Healing Potion)
   clears it.
8. **Fire Plume boss (Eruption)**: wider fire pools that linger 10 s.
9. **Silithus boss (Burrow)**: vanishes at 66% and 33%, a circle under you, it bursts up 2 s later.
10. **Forge, third column (Crafting Bench)**: recipes unlock per map's first clear; one crafted affix
    per item ("crafted prefix" in the tooltip), free to remove. Forge prices are about a third of
    before.
11. **Gem quality**: dropped supports show "Quality N%"; select one at the forge and Polish it
    (+5%, up to 20%). Socket tooltips show quality too.
12. **Arcanist Lyra**: a "Skill Tomes" shelf under the support gems (four unowned class skills).
13. **Death**: respawning now also costs 5% of the level's XP in Normal (more in later cycles).
14. **Champions**: Volatile packs leave burst circles where they die; Vampiric packs heal on hit.
15. **Map objectives**: open a map at the Map Device; the road header's second line shows its
    objective (e.g. "Objective: Champion Hunt 0/8"); kill the boss and read the result banner.
16. **Collection (`U`)**: the card on the right; pick up a unique (F1 dev panel can drop one) and
    see it logged with the map and tier.
17. **Pinnacle**: give yourself a key quickly by editing the save (`pinnacle	1	0` line in
    `survivors-save-<class>.txt`), then the Map Device's Pinnacle row. Watch the six phase banners.
18. **Passive tree (`P`)**: now ~1,500 nodes on a 4,900 px canvas. Pan to the tips of each wing
    for the apex keystones; check nothing overlaps and that zooming out still shows the whole tree.
19. **Objective preview / recent finds**: the Map Device rows end with "Objective: ... for ...";
    after picking up a Rare or better, `U` shows it under "Recent finds". In Torment the rows show a
    "Second objective" too and the header joins both with "+". The Pinnacle's kill banner names the
    fastest phase and which map's treasure it chose.
20. **Tier sets**: F1 -> **+Class Set**, equip the four pieces from the bag (I). Hover one: the
    green set block should show 4/4 with both bonuses lit, and the stats panel should jump. Check
    the hero's look in the set's armour (cloth, leather, mail or plate). Transmute: with two other
    classes' pieces in the bag, put one on Smith Argus's anvil and press the green button.
21. **Play my route**: on the `M` map, right-click a few points along a path, press Enter, close the
    map, recall (`T`) and open that map again at the Map Device: the road should follow your points.
    Delete on the map puts the old road back.
22. **Feel pass**: hit a pack: each monster you hit gets a small red bar with a white chip that
    slides down. Get below a third of your health: the screen's edges turn red and pulse. Kill a
    boss: its banner, the drop banner and the objective result should all stay readable, the older
    ones as smaller lines under the newest.
23. **First-time tips**: a new character in Goldshire should get the town tip, then the road keys
    on the first map, the passive-point tip at level 2, and so on, one at a time. Delete
    `benilla-config\survivors-tips.txt` to see them all again.
24. **The screenshot tour** (the quickest check of everything above): run `.\tour-mod.ps1` from the
    repo root when you can leave the PC alone for about four minutes. It plays a Mage by itself in a
    throwaway copy of your settings, photographs every screen and a staged fight, and opens the
    folder of pictures. Send the AI that folder's path and it can check much of this list from them.
25. **Loot beams**: F1 -> drop a loot pack, or kill a boss. Uniques stand under an orange column,
    set pieces a green one, Epics a purple one; skill books and Rares with a T1 affix get a short
    cyan or white one. Walk away: the minimap (top right) keeps a coloured diamond on its rim
    pointing at them. Too bright, too faint or too thick? Say so; it is one number each.
26. **Header plate**: the top-centre header now sits on a dark plate with a thin gold edge: the zone
    and tier big, then the map's modifiers, the area level / packs / boss distance, and the
    objective in smaller coloured lines. Check the `·` dots draw (not boxes) and that it reads well.
27. **Impact**: take a big hit or stand near a boss slam: the camera should shake briefly (smooth,
    not jittery). Kill a map's end boss: the game should drop to slow motion for under a second
    and ease back. Too much? `SHAKE_SCALE` in `feel.rs` (0 turns shake off).
28. **Map Device**: `E` at the portal. The maps are a short list on the left (stars as dots, Open /
    Cleared / Locked); move the mouse over one and the right side shows its card: modifiers, area
    and item level, the boss, its three treasure uniques (lit once you found them) and the
    objective. One click on an open map still travels. Does it fit your screen?
29. **Loot fountain**: kill a boss or a champion: its drops should pop out, arc and land spread
    around the body, each label appearing (and a beam rising) as it lands. F1 -> drop a loot pack
    shows it in town too.
30. **Options**: press `Esc`. A card on the right lists Camera, Screen shake, Tips and Loot beams;
    click a row to change it. Try Camera: Mid or Close for a bigger hero (the open camera question
    from the review); it is remembered for every hero.

What to watch for: the forge window is now 1010 px wide (three columns); check it fits your
screen. The Burrow hides the boss with `Visibility::Hidden`; if the boss model still shows, it
needs a different hiding trick.

## Still to do (designed, not built)

- **Tune by playing**: every number from the balance pass is a first guess (`balance.rs` lists the
  knobs). The model test keeps the per-map targets honest when a knob moves.
- **Duskwood's "light dims"** part of the Night Terror twist (needs a lighting hook).
- **Co-op with the brother** (VISION 9.3): scope with the owner first.

## Working notes

- The owner often games while the AI works: builds ran at below-normal CPU priority via a small
  PowerShell wrapper (set the process priority to `BelowNormal` before calling cargo; children
  inherit it). A build took 7 to 25 minutes depending on load.
- No game windows without asking; auto-mode tests need `BENILLA_HOME` (see AGENTS.md).
