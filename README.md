<div align="center">

# Torn of Elwynn

**A Path of Exile / Diablo-style action RPG set in World of Warcraft's Azeroth, built on top of
[Azeroth Survivors](https://wow.aethus.pl/) and a from-scratch WoW 1.12.1 client engine
(Rust + [Bevy](https://bevy.org)).**

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue.svg)](LICENSE-MIT)

</div>

> **Built on other people's work.** This project started as a copy of
> [OutThisLife/azeroth-survivors-re](https://github.com/OutThisLife/azeroth-survivors-re), the
> source build of *Azeroth Survivors*, a free fan-made WoW roguelike by **Aethus**
> ([play the original](https://wow.aethus.pl/)). It has since gone its own way, as an ARPG rather
> than a survivors game, so it is kept as a separate repository instead of a fork. See
> [Credits](#credits).

## What it is

A loot-and-build ARPG in Azeroth: a town hub in Goldshire, a Map Device that opens zones as maps
with tiers and modifiers, packs of monsters along real roads, champions and bosses with
mechanics, gear with prefixes, suffixes and uniques, skills with support-gem sockets, a large
passive tree, a forge, potions and a stash. The design and roadmap are in [VISION.md](VISION.md);
controls are in [CONTROLS.md](CONTROLS.md).

It is a personal hobby project, played locally and offline. No server, no login, no account.

## Play it (Windows)

```powershell
cargo build --profile play -p warcraft-survivors
.\play-mod.ps1
```

`play-mod.ps1` points the game at a WoW 1.12.1 `Data` folder (by default `..\Data`, next to this
repository) and starts `target\play\warcraft-survivors.exe`. Notes for building and testing are in
[AGENTS.md](AGENTS.md).

## The game data (not in this repo)

This repo ships **no Blizzard content**: no art, models, sounds, maps, MPQ contents or FrameXML.
The game reads a WoW 1.12.1 client's `Data` folder at runtime, which you supply yourself.

The upstream scripts (`make build`, `scripts/fetch-data.sh`) can still download the English
1.12.1 client and build the browser version; see
[the upstream README](https://github.com/OutThisLife/azeroth-survivors-re#readme).

## Credits

This project would not exist without:

- **Aethus**, creator of *Azeroth Survivors*, the free fan game this started from:
  [wow.aethus.pl](https://wow.aethus.pl/).
- **[OutThisLife/azeroth-survivors-re](https://github.com/OutThisLife/azeroth-survivors-re)**:
  the source build of Azeroth Survivors this repository was copied from. The full history up to
  the split is kept in this repository's git log.
- **[benilla](https://github.com/samwhosung/benilla)** by samwhosung: the from-scratch WoW 1.12.1
  client the game runs on.
- **[wenilla](https://github.com/Arnesen/wenilla)** by Arnesen: benilla for the browser, with a
  local host and realm service.
- **[Bevy](https://bevy.org)** and the other open-source crates listed in `Cargo.lock`, and the
  vendored components under `third_party/`.

The ARPG changes (mostly under `crates/benilla-app/src/survivors/`, marked `Local mod:`) are by
MetinUnlu.

## Legal

This is a free, non-commercial fan project. It is not affiliated with or endorsed by Blizzard
Entertainment or by the authors credited above. World of Warcraft and Azeroth are trademarks of
Blizzard Entertainment, Inc.; the screenshots in `docs/screenshots/` show World of Warcraft art
rendered from a user-supplied client, and that art is © Blizzard Entertainment.

The code is licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option,
as the upstream projects are; their copyright notices in those files are kept. The vendored
components under `third_party/` keep their own licenses.
