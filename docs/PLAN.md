# Plan

| Step | What | State |
|---|---|---|
| 1 | Deliver a Gen 4 gift | Works on a real DS with English Diamond and SoulSilver. Other games: pretend DS only. |
| 2 | Gen 5 gifts (Black, White, Black 2, White 2) | Built. Tested with the pretend DS only. Needs someone with one of these games. |
| 3 | Trading (GTS): send Pokémon to the DS, receive them, keep copies | Works on a real DS with English Diamond. Other games: pretend DS only. |
| 4 | Trade evolutions | Trading there and back works on a real DS with English Diamond; an evolution hasn't been seen there yet. |
| 5 | More event formats: `.wc4`, `.pgt`, `.zip` | |
| 6 | Installers for Windows, macOS and Linux | Windows builds. macOS and Linux not tried. |
| 7 | Android app as a remote for the desktop app | |

No public server: everyone runs the app at home. Android can't be the server itself, because the DS always asks for DNS
on port 53, which Android doesn't let normal apps open.

## Trade evolutions

Goal: trade a Pokémon to the app, trade it back, and it evolves.

Read in the Platinum decompilation (`pret/pokeplatinum`, `src/gts_application/screens/trade.c`):

- After a GTS trade the game itself checks whether the received Pokémon evolves by trade, including held items such as
  Metal Coat, and plays the evolution.
- **But** when a deposited Pokémon comes back, the game compares species and personality value with the one it
  deposited. If both match, it treats it as "taken back" and does **not** evolve it.
- A Pokémon chosen from the GTS **search results** has no such check.

So it takes two trades, both through "offer a Pokémon":

1. The player offers, say, Haunter. The app keeps it and gives a stand-in: a Lv. 5 Pokémon named STAND-IN.
2. The player offers the stand-in. The app gives the Haunter back. Species and personality differ from what was offered,
   so the game treats it as a trade and evolves it.

A second Pokémon can take the stand-in's place, so several can evolve in a row.

Rules:

- Everything is on disk **before** the game is told "done", and what goes to a game leaves a copy behind.
- Once a game has seen what waits for it, that no longer changes until the game confirms that it has it.
- A Pokémon's data is never changed: the game does the evolving.
- A Pokémon that can't evolve this way (wrong or missing item, Everstone) isn't taken; the player takes it back.

Still to see on a real DS: trading with HeartGold and SoulSilver, all of Gen 5, and the Karrablast/Shelmet pair. For the pair, the
stand-in is the other one of the two and holds an Everstone, which must be taken off before it is offered.

## The online login

Before trading, and in Gen 5 before anything at all, games log in to a second server (UDP 27900, TCP 29900 and 29901) that tells
them their profile number. The save remembers the first one it got; any other number is error 60000. The app works the
number out from what the console sends, so it is always the same. A cartridge that was online before the app existed
needs its Friend Code typed in, which contains the number.

## Sources

Behaviour was learnt from PokeGiftPlus (GPL-3.0), PokeGateway (no licence), AltWFC (AGPL-3.0) and the pret
decompilations. The code here was written separately. Don't copy theirs in: the licences differ.
