# Giftling

Sends old Pokémon Mystery Gifts to your own Nintendo DS over Wi-Fi, and trades Pokémon with it, from your own computer.

Nintendo [closed the online service for DS games](https://en-americas-support.nintendo.com/app/answers/detail/a_id/6026/)
on 20 May 2014, and these features stopped working with it. This app stands in for that service on your home network, so
that people who own the games can still use them. The game isn't modified: gifts arrive
through its own Mystery Gift menu, and trades go through its own trading counter (GTS).

![The Gifts page, with a gift chosen for Platinum](docs/guide/gifts.png)

**New here? [GUIDE.md](GUIDE.md) shows every step, with pictures.**

## What has been tried

**Only Diamond and SoulSilver have been tested on a real DS.** Everything else has only been tried with a simulated one, so
expect surprises, and save your game first. If you run into a problem, please
[open an issue](https://github.com/jakkarudev/giftling/issues).

| | Real DS | Simulated DS |
| --- | --- | --- |
| Gifts for Diamond and SoulSilver (English) | Works | Works |
| Gifts for Pearl, Platinum, HeartGold | Not tried | Works |
| Gifts for Black, White, Black 2, White 2 | Not tried | Works |
| Trading there and back with Diamond (English) | Works | Works |
| A Pokémon evolving by such a trade | Not seen yet | Works |
| Trading with the other games | Not tried | Works |

The app itself has only been used on Windows. The automatic tests also run on macOS and Linux, but nobody has tried the app
there yet. If you try something from this list, please open an issue and say how it went, even if it worked.

## What it does

- Reads gift files: `.myg`, `.pcd`, `.pgf`, `.wc5` and `.wc5full`, single files or whole folders.
- Shows what's inside each gift: Pokémon, level, moves, held item, trainer and the message on the card.
- Keeps Pokémon from your game in a box on your computer, and sends them (or `.pk4` and `.pk5` files) back.
- Evolves Pokémon that need a trade: send one out and back, and the game evolves it.
- Has a practice delivery with a simulated DS, which needs no console and no certificate.
- Guides you through the setup, and explains error codes and common problems.

## You bring

- **Gift files.** The app includes none. The guide says [where to find them](GUIDE.md#where-to-find-gift-files).
- **A Wii certificate** (`WII_NWC_1_CERT.p12`), extracted from your own Wii. A real DS won't log in without it. Never
  commit or share it: it holds a private key.

## Install it

Windows: download the installer from [Releases](https://github.com/jakkarudev/giftling/releases). It isn't signed, so Windows
may warn you about an unknown publisher. For macOS and Linux, build it yourself.

## Build it

Needs Rust, Node.js and [Tauri's system requirements](https://tauri.app/start/prerequisites/).

```sh
cd app
npm install
npx tauri dev      # develop
npx tauri build    # installer for this system
```

Tests: `cargo test --workspace`. If you haven't built the page before, run `npm run build` in `app` first.

On Windows, the app offers to add its own firewall rule, because Windows blocks a DS without asking. It uses TCP ports
53, 80, 443, 29900 and 29901, and UDP ports 53 and 27900.

On Linux, ports below 1024 need permission: `sudo setcap cap_net_bind_service=+ep <the app>`.

## Where things are

- `crates/core`: everything the DS talks to. DNS, login, gift download, trading, SSL 3.0, certificates, gift library,
  Pokémon box.
- `crates/fake-ds`: the pretend DS. Shares no code with `core` on purpose, so it can catch its mistakes.
- `crates/server-cli`: the server without a window.
- `app/src`: the interface (React). `app/src-tauri`: the desktop shell (Tauri).

## How it works

A DS asks a DNS server where Nintendo is. With this app as its DNS server, the answer is your computer. The app then plays
the part of each old service: the connection test, the login, the gift server and the GTS. That includes SSL 3.0, which
modern systems no longer offer, so `crates/core/src/ssl3.rs` implements the small part a DS needs.

SSL 3.0 is broken by today's standards. It's here only to talk to a DS on your home network. The app listens only while
delivery is on, and only on the network you choose. On a Mac, ports 53, 80 and 443 are open on every network it's connected
to, because macOS doesn't allow less. Don't make any of these ports reachable from the internet.

## Preservation and copyright

Giftling exists to preserve a part of these games that is no longer officially available. It isn't meant to compete with
or replace anything Nintendo offers today, and it's free.

**It's unofficial.** Giftling is a fan project. It isn't affiliated with, endorsed by or supported by Nintendo, The Pokémon
Company, Creatures Inc. or GAME FREAK. Pokémon, Nintendo DS and the names of the games, characters and items are trademarks
of their owners. They're used here only to say what the app works with.

**What belongs to others isn't included.** There are no games, ROMs, saves, gift files, sprites, music, certificates or keys
in this repository or in the app. The app doesn't change your game or help to copy one. If you ask it to, it downloads
sprites from the PokeAPI collection to your own computer. Those pictures belong to their owners too.

**What's yours to check.** Use Giftling with games and consoles you own, for yourself, at home. Please don't sell gifts or
Pokémon you made available with it. What you may do with gift files and certificates depends on the law where you live, and
nothing here is legal advice.

**Do you own rights to something here and have a concern?** Please open an issue. It will be taken seriously and dealt with
quickly.

## Licence

Copyright (C) 2026 jakkarudev

Giftling is free software under the [GNU General Public License, version 3](LICENSE). You may use, study, change and share it.
If you share it or a changed version, you must do so under the same licence, with the source code. It comes without any
warranty. The licence covers the code of this project, and nothing that belongs to Nintendo or others.

Data from others is listed in [THIRD-PARTY.md](THIRD-PARTY.md), and the libraries and fonts in the built app in
[THIRD-PARTY-LICENSES.html](THIRD-PARTY-LICENSES.html).

The protocols were learnt from the work of others: PokeGiftPlus, PokeGateway, AltWFC and the pret decompilations. No code
was copied from them. The code was written with the help of Claude, an AI assistant.
