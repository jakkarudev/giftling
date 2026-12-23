export type Topic = {
  id: string;
  title: string;
  /** Error codes the DS shows. The last digit is only the number of the DS's connection, so it is ignored. */
  codes?: string[];
  why: string;
  fix: string[];
  caution?: string;
  /** Something the app can do about it, shown under the steps. */
  offers?: "setup" | "gifts" | "trade" | "firewall" | "friendcode";
};

export const groups: { name: string; topics: Topic[] }[] = [
  {
    name: "Joining the Wi-Fi",
    topics: [
      {
        id: "hotspot-password",
        title: "The DS can't join the hotspot",
        codes: ["51100", "51300"],
        why: "Almost always the password. DS games are too old for the passwords modern phones and routers use (WPA2 and WPA3), so typing the right password doesn't help. The hotspot must have no password at all. An old saved connection on the DS causes the same error.",
        fix: [
          "On the phone, set the hotspot's security to **None** or **Open**, and its band to **2.4 GHz**.",
          "Turn the hotspot off and on again. Some phones only apply the change then.",
          "Give the hotspot a new, short name, such as POKE2, so that no old settings are reused.",
          "On the DS, open **Nintendo WFC Settings**, choose your connection and erase it.",
          "Search for an access point again. The hotspot must show an **open padlock**. If the padlock is closed, the phone still uses a password.",
        ],
        offers: "setup",
      },
      {
        id: "hotspot-missing",
        title: "The DS can't find the hotspot",
        codes: ["51099"],
        why: "A DS only sees 2.4 GHz Wi-Fi, and only when it is close by.",
        fix: [
          "Set the hotspot's band to **2.4 GHz**. Some phones call this **Extend compatibility** or **Maximize compatibility**.",
          "Check that the hotspot is still on. Phones often switch it off when nobody is using it.",
          "Hold the DS right next to the phone and search again.",
          "Still nothing? Try another phone or an old router. Some newer phones don't get along with the DS.",
        ],
      },
      {
        id: "unsupported-security",
        title: "“The access point's security settings are not supported”",
        codes: ["51110"],
        why: "The network uses WPA2 or WPA3, which DS games can't use. On a DSi, the Advanced Setup connections (4 to 6) know newer passwords, but DS games can't use those connections.",
        fix: ["Use a hotspot with **no password**, or an old router set to WEP.", "On a DSi, set it up as **connection 1, 2 or 3**."],
        offers: "setup",
      },
      {
        id: "no-open-option",
        title: "My phone can't make a hotspot without a password",
        why: "iPhones always use a password, and so does the hotspot built into Windows. Some Android phones hide the open option.",
        fix: [
          "Use another Android phone. Older ones often work best.",
          "Or use an old Wi-Fi router with 2.4 GHz and no password or WEP. It doesn't need internet: connect this computer and the DS to it.",
          "Avoid a router's guest network. It often stops devices from reaching each other.",
        ],
      },
      {
        id: "no-address",
        title: "The DS joins the Wi-Fi but gets no address",
        codes: ["52000"],
        why: "The phone or router didn't give the DS an address.",
        fix: [
          "On the DS, check that **Auto-obtain IP Address** is set to **Yes**. Only the DNS is typed in by hand.",
          "Check that the phone hasn't reached its limit of connected devices.",
          "Turn the hotspot off and on again, then test again.",
        ],
      },
    ],
  },
  {
    name: "Reaching this app",
    topics: [
      {
        id: "shaky",
        title: "Trying again always fails, and the app stops at Connected",
        codes: ["52200"],
        why: "After a failed connection, the game can get stuck: every new try fails too, although nothing is wrong any more. Answering **Yes** when it asks to connect again doesn't help.",
        fix: [
          "Turn the DS **completely off** and on again. Only wait if the game says that it is saving.",
          "Load your save and connect once more. Nothing is lost when it stops here.",
          "If it still fails, turn the hotspot off and on again, and compare the DNS numbers in the app with those on the DS.",
        ],
      },
      {
        id: "blocked",
        title: "The connection test fails and nothing moves in the app",
        codes: ["52100", "20100"],
        why: "The DS is on the Wi-Fi, but it doesn't reach this computer. The usual reason is a firewall that blocks it without telling you. The parcel stopping at **DS found** has the same cause.",
        fix: [
          "In the app, check that **Delivery on** is shown at the top right.",
          "Let this app through the firewall. On Windows, use the button below.",
          "Check that the app is using the **hotspot's network**, not Ethernet or a VPN. If you change it, the DNS numbers change too.",
          "On the DS, check that **Auto-obtain DNS** is **No**, and that Primary and Secondary DNS both match the app's numbers exactly.",
          "Disconnect any VPN on this computer while you play.",
          "If your antivirus has its own firewall, allow this app there as well.",
        ],
        offers: "firewall",
      },
      {
        id: "dns-changed",
        title: "It worked before, and now it doesn't",
        why: "Phones often give this computer a new address when the hotspot restarts. The DNS numbers on your DS are then out of date.",
        fix: [
          "Check that this computer is on the hotspot. It may have gone back to your normal Wi-Fi by itself.",
          "In **Connect your DS**, turn delivery off, choose the hotspot's network and turn it on again.",
          "Compare the DNS numbers with the ones on your DS, and type in the new ones if they differ.",
        ],
        offers: "setup",
      },
      {
        id: "network-missing",
        title: "The hotspot isn't in the app's network list",
        why: "The list shows the networks this computer is on right now. It only has the computer's own names, such as Wi-Fi, and not the hotspot's name.",
        fix: [
          "Join the hotspot with this computer first, then come back to this window. The list updates by itself.",
          "Choose the entry for your **Wi-Fi**. Entries for a VPN, WSL, Hyper-V or Ethernet won't reach your DS.",
        ],
        offers: "setup",
      },
      {
        id: "cant-turn-on",
        title: "Delivery won't turn on",
        why: "The app needs ports 53, 80 and 443 on this computer, and 27900, 29900 and 29901 for trading and Gen 5. Another program is using one of them, or the network has changed.",
        fix: [
          "If the message says the address is gone, choose the network again.",
          "Close other web servers, DNS tools and ad blockers that run on this computer, then try again.",
          "Check that this app isn't open twice.",
          "On Linux, the app needs permission to use these ports. The README has the command.",
        ],
        offers: "setup",
      },
    ],
  },
  {
    name: "Getting the gift",
    topics: [
      {
        id: "login",
        title: "The DS connects but can't log in",
        why: "The connection test doesn't need the certificate, but Mystery Gift does. Without the right one, the DS refuses to log in.",
        fix: [
          "Check that step 2 of **Connect your DS** says **Certificate added**.",
          "The file must be **WII_NWC_1_CERT.p12**. Certificates from a Wii U, the Wii Shop or the Wii system (IOP) don't work.",
          "The usual password is **alpine**.",
          "Turn delivery off and on again, then retry on the DS.",
        ],
        offers: "setup",
      },
      {
        id: "no-gift",
        title: "The game says there is no gift",
        why: "The app has no gift for this exact game and language. A US cartridge doesn't take gifts chosen for a European one.",
        fix: [
          "In **Gifts**, choose the game that is in your DS.",
          "Choose the language of the cartridge, not of your DS. For English, try both US and Europe. Black and White have only one English version.",
          "Click a card and then **Send this gift**, so that it says **Chosen**. Then try again on the DS.",
        ],
        offers: "gifts",
      },
      {
        id: "frozen",
        title: "The game is stuck, but the music keeps playing",
        why: "The game is waiting for an answer it isn't getting. An early version of this app caused this, and it has been fixed.",
        fix: [
          "Wait a full minute. The game usually gives up by itself and shows an error code.",
          "If the screen doesn't say it is saving, turn the DS off and on again.",
          "Check that you have the newest version of this app, and try once more.",
        ],
        caution: "Never turn the DS off while the game says it is saving.",
      },
      {
        id: "delivered-nothing",
        title: "The app says it was delivered, but the DS has nothing",
        why: "The app knows that it sent the gift, not that the game kept it. A practice delivery also moves the parcel, without involving your DS.",
        fix: [
          "Read the text box: if it says **practice**, your DS wasn't part of it.",
          "In Mystery Gift, look at your Wonder Cards. The card should be there.",
          "The gift itself waits with the delivery person in any **Poké Mart** (Black and White: any **Pokémon Center**). For a Pokémon or an egg, keep a free place in your party.",
        ],
      },
      {
        id: "three-cards",
        title: "I can only have 3 gifts",
        why: "Diamond to SoulSilver have room for three Wonder Cards at a time, Black to White 2 for twelve. There is no limit on how many you receive in total.",
        fix: [
          "Pick up your gifts from the delivery person in any **Poké Mart**, then **save**.",
          "In Mystery Gift, open your Wonder Cards and delete the ones you have already picked up. You keep the gifts.",
          "Choose the next gift in the app and receive it.",
        ],
        caution: "Don't delete a card before you have picked up its gift, or the gift is lost.",
      },
      {
        id: "twice",
        title: "The game won't take the same gift again",
        why: "The game remembers which cards it has had, and can refuse one it already got.",
        fix: ["Choose a different gift.", "To receive the same one again, use another save, for example on a second cartridge."],
        offers: "gifts",
      },
      {
        id: "no-menu",
        title: "There is no Mystery Gift in the main menu",
        why: "The game hides it until you unlock it.",
        fix: [
          "In Diamond, Pearl and Platinum, go to the third floor of **Jubilife TV** and talk to the man there.",
          "Tell him **EVERYONE HAPPY**, then **WI-FI CONNECTION**.",
          "Save, then restart the game.",
          "In HeartGold and SoulSilver, play on a little and look again.",
          "In Black, White and their sequels, play until you have the Pokédex, save and restart.",
        ],
      },
      {
        id: "other-console",
        title: "The game says its Wi-Fi information belongs to another console",
        why: "The game was used online with a different DS before.",
        fix: ["If you don't need the friends in your Pal Pad, let the game update the information and go on.", "If you want to keep them, answer No and use the original DS."],
        caution: "Updating erases the friends in your Pal Pad.",
      },
    ],
  },
  {
    name: "Trading",
    topics: [
      {
        id: "friend-code",
        title: "The game shows error 60000",
        codes: ["60000", "61002"],
        why: "A cartridge remembers the number it got the first time it went online, and hangs up when it hears another one. This happens with trading, and with everything in Black and White. That number is part of the cartridge's Friend Code.",
        fix: [
          "In the game, open the **Pal Pad** and look at your own **Friend Code**: 12 digits.",
          "Choose that game and its language at the left of the **Trade** page.",
          "Type the 12 digits below and click **Save**. The app checks that they belong to this kind of game.",
          "Try again on the DS. You don't have to turn delivery off and on.",
          "For error **61002**, let this app through the firewall: see the topic about error 52100.",
        ],
        offers: "friendcode",
      },
      {
        id: "trade-how",
        title: "How do I make a Pokémon evolve by trading?",
        why: "The game only evolves a Pokémon when it seems to come from someone else. So it goes to the app, a stand-in keeps its place, and you trade the stand-in for your own Pokémon. Your Pokémon isn't changed by the app: the game does the evolving.",
        fix: [
          "On the **Trade** page, choose your game and **Evolve by trading**.",
          "In the game, offer the Pokémon at the trading counter. Any wish is fine.",
          "Leave the counter and go back in to receive the **STAND-IN**.",
          "Offer the stand-in, leave, and go back in. Your Pokémon comes home and evolves.",
          "Several at once: offer the next Pokémon instead of the stand-in. The one before it comes home and evolves.",
          "Some need an item, such as Metal Coat for Onix. Let them hold it before you offer them.",
          "For **Karrablast** and **Shelmet**, take the Everstone off the stand-in before you offer it.",
        ],
        caution: "Don't delete or release anything while a trade is under way, and let the game finish saving each time.",
        offers: "trade",
      },
      {
        id: "trade-refused",
        title: "The game or the app doesn't take my Pokémon",
        why: "The game itself refuses some Pokémon, and the app only hands out what your game can hold.",
        fix: [
          "Keep at least two Pokémon in your party, not counting eggs, and a free place in the party or a box.",
          "Eggs, Pokémon with certain special ribbons and some special forms can't be offered. That is a rule of the game.",
          "Diamond and Pearl don't know the new forms and items from Platinum. HeartGold's Apricorns don't work in older games either.",
          "Pokémon can't move between Diamond to SoulSilver and Black to White 2 this way.",
          "If the app has nobody to send back, your Pokémon waits at the counter. **Take it back** in the game, or choose someone in the app.",
        ],
        offers: "trade",
      },
      {
        id: "trade-lost",
        title: "Something went wrong in the middle of a trade",
        why: "The app saves every Pokémon before the game is told that it arrived, and keeps a copy of everything it sends. So it can always be sent again.",
        fix: [
          "Turn delivery on and go back to the counter. The trade usually picks up where it stopped.",
          "Missing something? On the **Trade** page, tick **Show copies** above your box.",
          "Click the Pokémon, then **Send to my game**, and offer any other Pokémon in the game.",
        ],
        offers: "trade",
      },
      {
        id: "trade-search",
        title: "Searching for a Pokémon finds nobody",
        why: "There are no other players here, only you and your box.",
        fix: ["Offer a Pokémon instead of searching. The one you chose in the app comes back for it."],
        offers: "trade",
      },
    ],
  },
  {
    name: "Gift files and the certificate",
    topics: [
      {
        id: "no-gifts",
        title: "The app has no gifts in it",
        why: "The app comes without gifts. You add the files yourself, once.",
        fix: [
          "In **Gifts**, click **Add a folder** and choose the folder with your gift files. Folders inside it are searched too.",
          "You only see gifts that fit the game and language you chose. Change those to see others.",
        ],
        offers: "gifts",
      },
      {
        id: "no-pictures",
        title: "I see paw prints instead of Pokémon",
        why: "The app comes without pictures, because they belong to Nintendo. It can download them for you once.",
        fix: [
          "In **Gifts**, click **Get pictures**. This computer must be online at that moment.",
          "New gifts can need new pictures. The button comes back when it does.",
          "Some gifts, such as Pokétch apps, have no picture.",
        ],
        offers: "gifts",
      },
      {
        id: "refused-files",
        title: "Some gift files are refused",
        why: "The app reads gifts as .myg and .pcd files (Diamond to SoulSilver) and .pgf, .wc5 and .wc5full files (Black to White 2).",
        fix: [
          "Files ending in .pk4 and .pk5 are Pokémon, not gifts. Add them on the **Trade** page.",
          "Files ending in .wc4 or .pgt can't be used.",
          "“Isn't meant for any Gen 4 game” means a developer's test card. The game would refuse it too.",
        ],
      },
      {
        id: "certificate",
        title: "The certificate is refused",
        why: "The file is a different one, damaged, or has another password.",
        fix: [
          "Choose **WII_NWC_1_CERT.p12**, exactly as it came from a Wii.",
          "Leave the password as **alpine**, unless whoever extracted the file changed it.",
          "Don't open the file by double-clicking it. Windows would install it, which this app doesn't need.",
        ],
        caution: "The file holds a private key. Don't share it or upload it anywhere.",
        offers: "setup",
      },
    ],
  },
];

export const topics = groups.flatMap((g) => g.topics);

const textOf = (t: Topic) => [t.title, t.why, ...t.fix, t.caution, ...(t.codes ?? []).map((c) => `error code ${c}`)].join(" ").replaceAll("**", "").toLowerCase();
const texts = new Map(topics.map((t) => [t.id, textOf(t)]));

/** Every word must be in the topic. Numbers are error codes: the start of one is enough. */
export function matches(topic: Topic, search: string) {
  const words = search.toLowerCase().split(/[\s,.:;!?"“”]+/).filter(Boolean);
  return words.every((word) =>
    /^\d{4,}$/.test(word) ? topic.codes?.some((c) => c.slice(0, 4) === word.slice(0, 4)) : texts.get(topic.id)!.includes(word),
  );
}
