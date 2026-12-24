import { useState, type ReactNode } from "react";
import { api, type Snapshot } from "./api";
import type { Run, Tab } from "./App";
import { Firewall } from "./Firewall";
import { generationOf, nameOf } from "./games";
import { Steps } from "./Rich";

type Props = { data: Snapshot; code: string; busy: boolean; run: Run; onTab: (tab: Tab) => void; onHelp: (topic: string) => void };

/** The whole setup, from nothing to a gift in the game. The controls sit in the step that needs them. */
export function Connect({ data, code, busy, run, onTab, onHelp }: Props) {
  const [chosen, setChosen] = useState<string | null>(null);
  const [password, setPassword] = useState("alpine");
  const [detailed, setDetailed] = useState(localStorage.getItem("guide") !== "short");
  const ip = data.serving_on ?? data.networks.find((n) => n.ip === chosen)?.ip ?? data.networks[0]?.ip;
  const on = data.serving_on !== null;
  const gone = on && !data.networks.some((n) => n.ip === data.serving_on);
  const gift = data.gifts.find((g) => g.id === data.offers[code]);
  const game = nameOf(code);
  const gen5 = generationOf(code) === 5;
  const tried = ["Diamond", "SoulSilver"].includes(game);
  const counter = gen5 ? "Pokémon Center" : "Poké Mart";
  const how = (steps: string[]) => detailed && <Steps of={steps} />;
  const help = (topic: string, label: string) => (
    <button className="link" onClick={() => onHelp(topic)}>
      {label}
    </button>
  );

  const addCertificate = () =>
    run(async () => {
      const [path] = await api.pick("certificate");
      if (!path) return;
      await api.importCertificate(path, password);
      // The running server still has the old one.
      if (data.serving_on) await api.startServer(data.serving_on);
      return { mood: "happy", text: "The certificate works! Your DS will trust this computer now." };
    });

  return (
    <div className="guide">
      <div className="intro">
        <p>
          {detailed
            ? "The first time takes about 15 minutes. After that, you only turn on the hotspot and delivery."
            : "The short version, for when you've done this before."}
        </p>
        <button
          onClick={() => {
            localStorage.setItem("guide", detailed ? "short" : "full");
            setDetailed(!detailed);
          }}
        >
          {detailed ? "Show the short version" : "Show every step"}
        </button>
      </div>

      <ol className="steps">
        <Step title="Choose a gift" done={gift !== undefined}>
          <p>
            {gift ? (
              <>
                <b>{gift.title}</b> is ready for {game}.
              </>
            ) : (
              <>Pick your game, the language of your cartridge, and one gift. You can change the gift at any time.</>
            )}
          </p>
          <div className="row">
            <button onClick={() => onTab("gifts")}>{gift ? "Change gift" : "Choose a gift"}</button>
          </div>
        </Step>

        <Step title="Add your Wii certificate" done={data.has_certificate}>
          <p>
            A DS only logs in to a server it trusts. The file <b>WII_NWC_1_CERT.p12</b>, extracted from any Wii, gives this app that trust. You
            add it once, and it stays on this computer.
          </p>
          {how([
            "Click **Choose certificate** and pick the file. Don't open it by double-clicking it.",
            "Leave the password as **alpine**, unless whoever extracted the file changed it.",
          ])}
          <div className="row">
            <label className="field">
              File password
              <input value={password} onChange={(e) => setPassword(e.target.value)} spellCheck={false} />
            </label>
            <button onClick={addCertificate} disabled={busy}>
              {data.has_certificate ? "Replace certificate" : "Choose certificate"}
            </button>
            {data.has_certificate && <span className="good">Certificate added</span>}
          </div>
        </Step>

        <Step title="Make a hotspot without a password">
          <div className="caution">
            <p>
              <b>The hotspot must have no password.</b> A DS can't join one that does, even if you type the password correctly. It also has to
              be 2.4 GHz.
            </p>
          </div>
          {how([
            "On an Android phone, open **Settings**, then **Network & internet** or **Connections**, then **Hotspot & tethering**.",
            "Give the hotspot a short, simple name, such as **POKEMON**.",
            "Set **Security** to **None** or **Open**.",
            "Set the **Band** to **2.4 GHz**. Some phones call this **Extend compatibility**.",
            "Turn the hotspot on. If it was on already, turn it off and on again so the changes count.",
          ])}
          <p>
            Anyone nearby can join, so turn it off when you're done. {help("no-open-option", "iPhone, or no open option?")}
          </p>
        </Step>

        <Step title="Turn on delivery" done={on && !gone}>
          <p>Join the hotspot with this computer, then turn on delivery for that network.</p>
          {how([
            "In this computer's Wi-Fi list, join the hotspot you just made.",
            "Disconnect any VPN. It can keep your DS from reaching this computer.",
            "Below, choose the network that belongs to your **Wi-Fi**, not Ethernet or a VPN.",
            "Click **Turn on**. If your system asks, allow this app.",
          ])}
          <div className="row">
            <label className="field">
              Network
              <select value={ip ?? ""} disabled={on || !ip} onChange={(e) => setChosen(e.target.value)}>
                {gone && <option value={ip}>No longer connected ({ip})</option>}
                {data.networks.length ? (
                  data.networks.map((n) => (
                    <option key={n.ip} value={n.ip}>
                      {n.name} ({n.ip})
                    </option>
                  ))
                ) : (
                  <option value="">No network found</option>
                )}
              </select>
            </label>
            <button
              className={on ? "" : "primary"}
              disabled={busy || !ip}
              onClick={() => run(() => (on ? api.stopServer() : api.startServer(ip!)))}
            >
              {on ? "Turn off" : "Turn on"}
            </button>
          </div>
          {gone && (
            <div className="caution">
              <p>
                <b>This computer left that network.</b> Join the hotspot again, turn delivery off, and turn it on for the new network. The DNS
                numbers may change.
              </p>
            </div>
          )}
          <Firewall state={data.firewall} busy={busy} run={run} />
        </Step>

        <Step title="Connect your DS">
          <p>
            In {game}'s main menu, open <b>Nintendo WFC Settings</b>. Join the hotspot, then type these numbers as both Primary and Secondary
            DNS:
          </p>
          {ip ? (
            <div className="dns" role="img" aria-label={`DNS ${ip}`}>
              {ip.split(".").map((part, i) => (
                <span key={i}>{part.padStart(3, "0")}</span>
              ))}
            </div>
          ) : (
            <p>
              <b>This computer isn't on a network yet.</b> Connect it, then come back.
            </p>
          )}
          {how([
            "Choose **Nintendo Wi-Fi Connection Settings**, then an empty connection. On a DSi, use 1, 2 or 3.",
            "Choose **Search for an Access Point** and tap your hotspot. It should have an **open padlock**. A test that fails now is fine.",
            "Tap the same connection again and scroll down to **Auto-obtain DNS**. Set it to **No**.",
            "Type the numbers above as **Primary DNS** and again as **Secondary DNS**. Include the zeros in front.",
            "Choose **Save Settings**.",
          ])}
          <p>{help("hotspot-password", "Error 51100, or a closed padlock?")}</p>
        </Step>

        <Step title="Test the connection">
          <p>
            On the DS, choose <b>Test Connection</b>. When it works, the parcel below moves to <b>Connected</b>.
          </p>
          <p>{help("blocked", "Error 52100, or nothing moves?")}</p>
        </Step>

        <Step title="Receive the gift">
          <p>
            In the main menu, choose <b>Mystery Gift</b>, <b>Receive Gift</b>, then {gen5 ? <b>the Wi-Fi option</b> : <b>Nintendo WFC</b>}. The
            parcel below follows your DS all the way.
          </p>
          {how([
            "Answer **Yes** if the game asks to connect or to save.",
            "Keep the DS on and close to the phone until the game says it has the gift.",
            "If the game says its Wi-Fi information belongs to another console, stop and read the help first. Going on erases your Pal Pad.",
          ])}
          {!tried && (
            <p>
              <b>Not tried on a real game yet:</b> gifts for {game} have only been tested with a simulated DS. Save your game first.
            </p>
          )}
          {gen5 && (
            <p>
              <b>No Mystery Gift in the menu?</b> Play until you have the Pokédex, save and restart the game.{" "}
              {help("friend-code", "Error 60000? The cartridge was online before.")}
            </p>
          )}
          {!gen5 && !code.startsWith("IP") && (
            <p>
              <b>No Mystery Gift in the menu?</b> Go to the third floor of Jubilife TV and tell the man there <b>EVERYONE HAPPY</b>, then{" "}
              <b>WI-FI CONNECTION</b>. Save and restart the game.
            </p>
          )}
        </Step>

        <Step title="Pick it up">
          <p>
            Load your game and talk to the delivery person in any <b>{counter}</b>. Then save.
          </p>
          {how([
            "Keep a free place in your party for a Pokémon or an egg.",
            gen5
              ? "The game holds twelve Wonder Cards at a time. Delete cards you have picked up to make room for more."
              : "The game holds three Wonder Cards at a time. Delete cards you have picked up to make room for more.",
            "Turn off the hotspot and delivery when you're done.",
          ])}
        </Step>
      </ol>
    </div>
  );
}

function Step({ title, done, children }: { title: string; done?: boolean; children: ReactNode }) {
  return (
    <li className={done ? "done" : ""}>
      <h2>{title}</h2>
      {children}
    </li>
  );
}
