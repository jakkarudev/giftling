# How to use Giftling

> Giftling is an unofficial fan project that preserves a service Nintendo closed in 2014. It isn't connected to Nintendo or
> The Pokémon Company. Use it with games you own. [More about preservation and copyright](README.md#preservation-and-copyright)

This guide takes you from a freshly opened app to a gift in your game, and then to trading. The first time takes about
15 minutes. The same steps are in the app, under **Connect your DS**, **Trade** and **Help**.

The screenshots use sample data. Paw prints stand where the app shows pictures once you download them.

- [What you need](#what-you-need)
- [Where to find gift files](#where-to-find-gift-files)
- [Get your first gift](#get-your-first-gift)
- [The next time](#the-next-time)
- [Trade with your game](#trade-with-your-game)
- [Evolve a Pokémon by trading](#evolve-a-pokémon-by-trading)
- [When something goes wrong](#when-something-goes-wrong)

> **What has been tested:** only English copies of **Diamond** (gifts, and trading a Pokémon there and back) and
> **SoulSilver** (gifts) on a real DS. The other games have only been tried with a simulated DS, and so has the evolving
> itself. Save your game before you start. If something goes wrong, please
> [open an issue](https://github.com/jakkarudev/giftling/issues).

## What you need

| | |
| --- | --- |
| **A DS, DS Lite, DSi or DSi XL** | With Diamond, Pearl, Platinum, HeartGold, SoulSilver, Black, White, Black 2 or White 2. |
| **A computer with Wi-Fi** | To run the app. The [README](README.md#install-it) explains how to install it. |
| **An Android phone** | For a hotspot without a password. An old router with 2.4 GHz and no password works too. |
| **Gift files** | `.myg` and `.pcd` for Diamond to SoulSilver; `.pgf`, `.wc5` and `.wc5full` for Black to White 2. The app has none in it: see [where to find them](#where-to-find-gift-files). |
| **A Wii certificate** | The file `WII_NWC_1_CERT.p12`, extracted from your own Wii. It holds a private key, so never share it. |

## Where to find gift files

The app comes without gifts, because they aren't ours to share. Fans have kept copies of the old events in public archives:

- [Project Pokémon's Events Gallery](https://github.com/projectpokemon/EventsGallery): event files from many years, sorted
  by generation and language.
- [DLS1-Files](https://github.com/InternalLoss/DLS1-Files): mostly what the official download server used to send, sorted
  by game code, such as `ADAE` for Diamond in US English.

These archives are run by other people, not by Giftling. Their keepers say they share the files to preserve them, but the
files come without a licence. Most were made for official events, so the rights probably belong to the companies behind the
games. Giftling claims no rights to them. Check what the law allows where you live.

The links are here only to help you find the archives. If you own rights to these files and want a link removed, please open
an issue.

To use one:

1. Open its page, click **Code**, then **Download ZIP**.
2. Unpack the ZIP. The app can't look inside it.
3. In the app, open **Gifts**, click **Add a folder** and choose the unpacked folder.

The app picks out the files it can use and skips repeats. An archive also has files for other games, so some being refused
is normal.

## Get your first gift

### 1. Choose a gift

1. Open **Gifts** and click **Add a folder**. Choose the folder with your gift files. Folders inside it are searched too.
2. On the left, choose your game and the **language of the cartridge**, which can differ from the language of your DS.
   Diamond to SoulSilver have separate US and European English versions. If one doesn't work, try the other.
3. Click a card to see what's inside, then click **Send this gift**.

Click **Get pictures** if you want to see the Pokémon and items. This needs the internet once.

![The Gifts page, with a gift chosen for Platinum](docs/guide/gifts.png)

**Want to try it without a DS?** Click **Practice delivery**. The app sends the gift to a simulated DS, and the parcel
travels along the path. Nothing happens on your real DS.

![The parcel has reached the end of the path after a practice delivery](docs/guide/practice.png)

### 2. Add your Wii certificate

A DS only logs in to a server it trusts, and this file gives the app that trust. You add it once.

1. Open **Connect your DS** and click **Choose certificate**. Don't open the file by double-clicking it.
2. Leave the password as `alpine`, unless whoever extracted the file changed it.

![Step 2 in the app, with the certificate added](docs/guide/certificate.png)

### 3. Make a hotspot without a password

**The hotspot must have no password.** DS games are too old for the passwords that modern phones use, so typing the right
one doesn't help.

1. On your Android phone, open the hotspot settings. They are usually under **Network & internet** or **Connections**.
2. Give the hotspot a short, simple name.
3. Set **Security** to **None** or **Open**.
4. Set the **Band** to **2.4 GHz**. Some phones call this **Extend compatibility**.
5. Turn the hotspot on. If it was already on, turn it off and on again.

![Step 3 in the app, with the hotspot settings](docs/guide/hotspot.png)

Anyone nearby can join an open hotspot, so turn it off when you're done. iPhones and the hotspot built into Windows
always use a password, so they don't work.

### 4. Turn on delivery

1. Connect your computer to the hotspot.
2. Disconnect any VPN.
3. In step 4 of **Connect your DS**, choose the network that belongs to your **Wi-Fi**.
4. On Windows, click **Let my DS in** if the app shows that button, and choose **Yes** when Windows asks. Without this,
   Windows blocks the DS and doesn't tell you.
5. Click **Turn on**.

![Step 4 in the app, with the network list and the firewall button](docs/guide/delivery.png)

### 5. Connect your DS

1. In the game's main menu, open **Nintendo WFC Settings**, then **Nintendo Wi-Fi Connection Settings**.
2. Choose an empty connection. On a DSi, use 1, 2 or 3, because games can't use 4 to 6.
3. Choose **Search for an Access Point** and tap your hotspot. It should have an **open padlock**. If the test fails now,
   that's fine.
4. Tap the same connection again, scroll down to **Auto-obtain DNS** and set it to **No**.
5. Type the numbers from the app as **Primary DNS**, and again as **Secondary DNS**. Include the zeros in front.
6. Choose **Save Settings**.

![Step 5 in the app, with the DNS numbers in large boxes](docs/guide/dns.png)

Your numbers will be different from the ones in this picture.

### 6. Test the connection

On the DS, choose **Test Connection**. When it works, the parcel in the app moves to **Connected**.

### 7. Receive the gift

1. In the game's main menu, choose **Mystery Gift**, then **Receive Gift**.
2. Choose **Nintendo WFC**. In Black, White and their sequels, choose the Wi-Fi option.
3. Answer **Yes** if the game asks to connect or to save.
4. Keep the DS on and near the phone until the game says it has the gift.

**Stop if the game says its Wi-Fi information belongs to another console.** Going on erases the friends in your Pal Pad.

**No Mystery Gift in the menu?** The game hides it until you unlock it:

- **Diamond, Pearl, Platinum:** go to the third floor of Jubilife TV and tell the man there `EVERYONE HAPPY`, then
  `WI-FI CONNECTION`. Save and restart the game.
- **HeartGold, SoulSilver:** play on a little and look again.
- **Black, White, Black 2, White 2:** play until you have the Pokédex, then save and restart the game.

### 8. Pick it up

1. Load your game and talk to the delivery person: in any **Poké Mart** in Diamond to SoulSilver, in any **Pokémon
   Center** in Black to White 2. For a Pokémon or an egg, keep a free place in your party.
2. Save the game.
3. Turn off the hotspot and delivery.

Diamond to SoulSilver hold three Wonder Cards at a time, and Black to White 2 hold twelve. To make room, delete cards in
the Mystery Gift menu. **Pick up the gift first**, or it is lost.

## The next time

1. Turn on the hotspot and connect your computer to it.
2. In **Connect your DS**, choose the network and click **Turn on**.
3. Check that the DNS numbers still match the ones on your DS. Phones often change them.
4. Choose a gift in the app and receive it on the DS.

## Trade with your game

Trading uses the same connection as gifts, so do steps 2 to 6 above first. The app stands in for the other player.
Pokémon you send out of the game arrive in **your box** in the app. You can also add `.pk4` files (Diamond to SoulSilver)
and `.pk5` files (Black to White 2) to the box.

**Where to trade in the game**

| Game | Place |
| --- | --- |
| Diamond, Pearl | The GTS in Jubilife City, after the Coal Badge |
| Platinum | The Global Terminal in Jubilife City, after your first badge |
| HeartGold, SoulSilver | The Global Terminal in Goldenrod City |
| Black, White, Black 2, White 2 | The Global Terminal in any Pokémon Center, after your first badge |

**How to swap**

1. In the app, open **Trade**, choose your game and choose **Swap with my box**.
2. Click a Pokémon in your box, then **Send to my game**. If the box is empty, do this after step 3.
3. In the game, choose **Trade** and offer the Pokémon you want to keep in the app. Ask for any Pokémon in return.
4. Leave the counter and go back in. The Pokémon from your box is waiting for you.
5. Save the game.

![The Trade page, with a Haunter ready to go to Platinum](docs/guide/swap.png)

Good to know:

- Offer a Pokémon; don't search for one. A search always finds nobody.
- Keep at least two Pokémon in your party, not counting eggs, and a free place in the party or a box.
- Pokémon can't move between Diamond to SoulSilver and Black to White 2 this way.
- The app keeps a copy of everything it sends. If a trade goes wrong, tick **Show copies** and send it again.

## Evolve a Pokémon by trading

Some Pokémon only evolve when they are traded, such as Kadabra, Machoke, Graveler and Haunter. The app takes your Pokémon
and gives you a small one called **STAND-IN**. You then trade the stand-in for your own Pokémon, and the game evolves it.

1. In the app, open **Trade**, choose your game and choose **Evolve by trading**.
2. In the game, offer the Pokémon that should evolve. Ask for any Pokémon in return.
3. Leave the counter and go back in. The **STAND-IN** arrives.
4. Offer the **STAND-IN** the same way.
5. Leave the counter and go back in. Your own Pokémon comes home and evolves.
6. Save the game.

![The four steps of an evolution in the app, with the first one done](docs/guide/evolve.png)

- **Items:** some Pokémon must hold an item, such as Metal Coat for Onix. Click a Pokémon in your box to see what it needs.
- **Everstone:** it stops a Pokémon from evolving. Take it off before you offer the Pokémon.
- **Several at once:** offer the next Pokémon instead of the stand-in. The one before it comes home and evolves.
- **Karrablast and Shelmet:** take the Everstone off the stand-in before you offer it.

Let the game finish saving each time, and don't delete or release anything halfway through.

## When something goes wrong

Look at how far the parcel gets, and at the error code on the DS. The last digit can differ from this table: it is the
number of the connection on your DS.

| What you see | What to do |
| --- | --- |
| **51100** or **51300**, or a closed padlock | The hotspot still has a password. Set its security to **None**, restart it, give it a new name, and set up the connection on the DS again. |
| **51099** | The DS can't see the hotspot. Set the band to **2.4 GHz** and hold the DS next to the phone. |
| **51110**, or "security settings are not supported" | The network uses WPA2 or WPA3. Use one without a password, and connection 1, 2 or 3 on a DSi. |
| **52000** | The DS got no address. Set **Auto-obtain IP Address** to **Yes** and restart the hotspot. |
| **52100** or **20100**, or the parcel stops at **DS found** | The DS doesn't reach your computer. Click **Let my DS in**, check that delivery is on for the right network, compare the DNS numbers, and turn off any VPN. |
| **52200** on every new try, or it stops at **Connected** | The game is stuck after an earlier failure. Turn the DS completely off and on again, then connect once more. |
| The parcel stops at **Logged in** | Check that the certificate is added and is the right file, then turn delivery off and on. |
| **The game says there is no gift** | Check that the game and cartridge language in the app are right, and that the gift says **Chosen**. |
| **60000** | The cartridge was online years ago and only accepts its own number. Open your **Pal Pad** in the game, and type your 12-digit Friend Code on the **Trade** page. |
| **61002** | Trading, and everything in Black to White 2, needs three more ports. Click **Let my DS in** again. |
| The game is stuck, but music plays | Wait a full minute. If the screen doesn't say it is saving, turn the DS off and on. **Never turn it off while it is saving.** |

The **Help** page in the app covers more problems. Type an error code or a few words.

**Still stuck?** [Open an issue on GitHub](https://github.com/jakkarudev/giftling/issues/new). Say which game, language and DS
you have, which system your computer runs, where the parcel stopped, and the error code. Never attach your Wii certificate or
a save file: issues are public.

![The Help page, showing the answer for error 52100](docs/guide/help.png)
