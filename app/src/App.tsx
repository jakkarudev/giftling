import { useCallback, useEffect, useMemo, useState } from "react";
import { api, type ImportReport, type Snapshot } from "./api";
import { Logo } from "./art";
import { Connect } from "./Connect";
import { picturesFor, speciesName } from "./contents";
import { Dialogue, type Line } from "./Dialogue";
import { generationOf, hueOf, nameOf } from "./games";
import { Gifts } from "./Gifts";
import { Help } from "./Help";
import { useJourney, type Journey } from "./journey";
import { downloadPictures, PicturesContext, type Pictures } from "./pictures";
import { deskOf, Trade } from "./Trade";

export type Tab = "gifts" | "trade" | "connect" | "help";
export type Run = (work: () => Promise<Line | null | void>) => Promise<void>;

const tabs: Record<Tab, string> = { gifts: "Gifts", trade: "Trade", connect: "Connect your DS", help: "Help" };

const remembered = localStorage.getItem("code");
export function App() {
  const [data, setData] = useState<Snapshot | null>(null);
  const [tab, setTab] = useState<Tab>("gifts");
  const [code, setCode] = useState(remembered ?? "CPUE");
  const [topic, setTopic] = useState<string | null>(null);
  const [notice, setNotice] = useState<Line | null>(null);
  const [busy, setBusy] = useState(false);
  const [dropping, setDropping] = useState(false);
  const [journey, forgetJourney] = useJourney();
  const [pictures, setPictures] = useState<Pictures>({});
  const [progress, setProgress] = useState<number | null>(null);

  const refresh = useCallback(async () => setData(await api.snapshot()), []);
  useEffect(() => void api.pictures().then(setPictures, () => {}), []);
  useEffect(() => {
    refresh().catch((e) => setNotice({ mood: "sorry", text: String(e) }));
  }, [refresh]);
  useEffect(() => localStorage.setItem("code", code), [code]);
  // Networks and firewall rules change outside this window.
  useEffect(() => {
    const look = () => void refresh().catch(() => {});
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [refresh]);

  // Trades change what is in the box while nobody clicks anything.
  useEffect(() => {
    let timer: number | undefined;
    const stop = api.onStep(({ kind }) => {
      if (!kind.startsWith("trade")) return;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void refresh().catch(() => {}), 150);
    });
    return () => (window.clearTimeout(timer), stop());
  }, [refresh]);

  const help = useCallback((id: string) => {
    setTopic(id);
    setTab("help");
  }, []);

  /** Does something, then shows the result; whatever goes wrong ends up in the dialogue box. */
  const run = useCallback<Run>(
    async (work) => {
      setBusy(true);
      setNotice(null);
      try {
        const line = await work();
        await refresh();
        if (line) setNotice(line);
      } catch (e) {
        const text = String(e);
        const action = text.startsWith("Can't open port") ? { label: "What can I do?", run: () => help("cant-turn-on") } : undefined;
        setNotice({ mood: "sorry", text, action });
      } finally {
        setBusy(false);
      }
    },
    [refresh, help],
  );

  const importPaths = useCallback(
    (paths: string[]) =>
      run(async () => {
        if (!paths.length) return;
        if (tab === "trade") return told(await api.importPokemon(paths), "Pokémon", "Pokémon", "your box", ".pk4 or .pk5");
        setTab("gifts");
        return told(await api.importGifts(paths), "gift", "gifts", "your collection", ".myg, .pcd, .pgf or .wc5full");
      }),
    [run, tab],
  );
  const pick = (what: "files" | "folder" | "pokemon") => api.pick(what).then(importPaths);
  useEffect(() => api.onDrop(setDropping, (paths) => void importPaths(paths)), [importPaths]);

  const offered = data?.gifts.find((g) => g.id === data.offers[code]);
  const missing = useMemo(() => picturesFor(data?.gifts ?? [], data?.trades.pokemon.map((b) => b.pokemon) ?? []).filter((name) => !pictures[name]), [data?.gifts, data?.trades, pictures]);
  const getPictures = () =>
    run(async () => {
      setProgress(0);
      try {
        const lost = await downloadPictures(missing, setProgress);
        return { mood: "happy", text: lost ? `Done! ${lost} pictures don't exist in the collection.` : "Done! Click a card to see more." };
      } finally {
        setProgress(null);
        setPictures(await api.pictures());
      }
    });
  const practise = () =>
    run(async () => {
      forgetJourney();
      await api.practice(code);
    });

  const line = useMemo<Line>(() => {
    if (!data) return { mood: "calm", text: "Opening the post office..." };
    if (journey) return journeyLine(journey, help);
    if (notice) return notice;
    if (tab === "help") return { mood: "calm", text: "Stuck? Type the error code from your DS, or pick what it looks like." };
    const game = nameOf(code);
    if (data.warnings[0]) return { mood: "sorry", text: data.warnings[0] };
    if (tab === "trade") return tradeLine(data, code);
    if (!data.gifts.length)
      return {
        mood: "calm",
        text: "Welcome to Giftling! First, add some gift files. A whole folder is fine.",
        action: { label: "Add a folder", run: () => void pick("folder") },
      };
    if (!offered) return { mood: "calm", text: `Which gift should I deliver to ${game}? Click one to see what's inside.` };
    if (data.serving_on && data.has_certificate)
      return { mood: "happy", text: `“${offered.title}” is ready. On your DS, open Mystery Gift in ${game}.` };
    if (tab === "gifts")
      return {
        mood: "happy",
        text: `“${offered.title}” is wrapped for ${game}! Next, let's connect your DS.`,
        action: { label: "Connect my DS", run: () => setTab("connect") },
      };
    if (!data.has_certificate)
      return { mood: "calm", text: "A real DS needs a Wii certificate. No Wii yet? You can still watch a practice delivery." };
    return { mood: "calm", text: "Turn on delivery, then type the DNS numbers into your DS." };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data, journey, notice, code, offered, tab]);

  return (
    <PicturesContext value={pictures}>
    <div className="app" data-game={hueOf(code)}>
      <header>
        <Logo />
        <h1>Giftling</h1>
        <nav aria-label="Pages">
          {(Object.keys(tabs) as Tab[]).map((t) => (
            <button key={t} className="tab" aria-current={tab === t ? "page" : undefined} onClick={() => setTab(t)}>
              {tabs[t]}
            </button>
          ))}
        </nav>
        <span className={`power ${data?.serving_on ? "on" : ""}`}>{data?.serving_on ? "Delivery on" : "Delivery off"}</span>
      </header>

      <main>
        {data && tab === "gifts" && (
          <Gifts
            data={data}
            code={code}
            busy={busy}
            missing={missing.length}
            progress={progress}
            onPictures={getPictures}
            onCode={(c) => {
              setCode(c);
              setNotice(null);
              forgetJourney();
            }}
            onAdd={pick}
            onOffer={(gift) => {
              forgetJourney();
              void run(() => api.offerGift(code, gift));
            }}
          />
        )}
        {data && tab === "trade" && (
          <Trade
            data={data}
            code={code}
            busy={busy}
            missing={missing.length}
            progress={progress}
            run={run}
            onPictures={getPictures}
            onCode={(c) => {
              setCode(c);
              setNotice(null);
              forgetJourney();
            }}
            onAdd={pick}
            onTab={setTab}
            onHelp={help}
          />
        )}
        {data && tab === "connect" && <Connect data={data} code={code} busy={busy} run={run} onTab={setTab} onHelp={help} />}
        {data && tab === "help" && <Help data={data} code={code} busy={busy} run={run} open={topic} onOpen={setTopic} onTab={setTab} />}
      </main>

      <Dialogue
        route={tab === "trade" ? "trade" : "gift"}
        line={line}
        journey={journey}
        wrapped={tab === "trade" ? data?.trades.plans[generationOf(code)].kind === "evolve" : offered !== undefined}
        practice={offered && !busy && tab !== "trade" ? practise : undefined}
        onDismiss={journey || notice ? () => (forgetJourney(), setNotice(null)) : undefined}
      />
      {dropping && <div className="drop">{tab === "trade" ? "Drop your Pokémon here!" : "Drop your gifts here!"}</div>}
    </div>
    </PicturesContext>
  );
}

/** What came of adding files. */
function told(r: ImportReport, one: string, many: string, where: string, files: string): Line {
  const [first] = r.refused;
  if (r.added) {
    const skipped = r.refused.length ? ` ${r.refused.length} couldn't be used.` : "";
    return { mood: "happy", text: `Added ${r.added} ${r.added === 1 ? one : many} to ${where}!${skipped}` };
  }
  if (first) return { mood: "sorry", text: `${first[0]}: ${first[1]}` };
  if (r.already_there) return { mood: "calm", text: "You already have all of those." };
  return { mood: "sorry", text: `There are no ${many} in there. They end in ${files}.` };
}

function tradeLine(data: Snapshot, code: string): Line {
  const plan = data.trades.plans[generationOf(code)];
  const desk = deskOf(data, code);
  const game = nameOf(code);
  if (desk?.waiting) return { mood: "happy", text: `Something is waiting for ${game} at the counter. Go back in to pick it up.` };
  if (plan.kind === "evolve") {
    if (desk?.owed.length) return { mood: "calm", text: "Your Pokémon is safe here. Offer the stand-in in your game to bring it home." };
    return { mood: "calm", text: `Which Pokémon should evolve? Offer it at the trading counter in ${game}.` };
  }
  if (plan.send) return { mood: "happy", text: `All set! Offer any Pokémon at the trading counter in ${game}.` };
  return { mood: "calm", text: "Choose a Pokémon from your box to send, or pick “Evolve by trading”." };
}

const inDetail = (detail: string) => (detail.startsWith("#") ? speciesName(Number(detail.slice(1))) : detail);

function atCounter({ trade }: Journey): Line {
  const { kind, detail } = trade!;
  const what = inDetail(detail);
  switch (kind) {
    case "tradeoffer":
      return { mood: "happy", text: `${what} arrived safely! Now leave the counter in your game and go back in.` };
    case "tradewait":
      return { mood: "sorry", text: `Your Pokémon waits at the counter: ${what}. You can take it back in the game.` };
    case "tradeanswer":
      return { mood: "calm", text: `${what} is on its way to your game...` };
    case "tradedone":
      return { mood: "happy", text: `${what} is in your game now! Let the game finish saving.` };
    case "tradeback":
      return { mood: "calm", text: `${what} went back into your game.` };
    case "tradesearch":
      return { mood: "calm", text: "Nobody else trades here, so searching finds nothing. Offer a Pokémon instead." };
    default:
      return { mood: "calm", text: "Your DS is at the trading counter. Offer a Pokémon there." };
  }
}

function journeyLine(j: Journey, help: (topic: string) => void): Line {
  const who = j.practice ? "The practice DS" : "Your DS";
  if (j.failed) {
    const { kind, detail } = j.failed;
    const action = (topic: string) => ({ label: "What can I do?", run: () => help(topic) });
    if (kind === "profile") return { mood: "sorry", text: `${who} hung up: ${detail}.`, action: action("friend-code") };
    if (kind.startsWith("trade")) return { mood: "sorry", text: `The trade didn't work: ${detail}.`, action: action("trade-refused") };
    if (kind === "login") return { mood: "sorry", text: `${who} couldn't log in: ${detail}.`, action: action("login") };
    if (kind === "giftcount" || kind === "giftlist")
      return { mood: "sorry", text: `${who} is here, but there's ${detail}.`, action: action("no-gift") };
    return { mood: "sorry", text: `${who} got stuck: ${detail}.`, action: action("frozen") };
  }
  if (j.trade) return atCounter(j);
  const gift = j.gift ? `“${j.gift}”` : "the gift";
  switch (j.at) {
    case 1:
      return { mood: "calm", text: `${who} is calling...` };
    case 2:
      return { mood: "calm", text: `${who} is connected!` };
    case 3:
      return { mood: "calm", text: `${who} has logged in. Just a moment...` };
    case 4:
      return { mood: "calm", text: `Handing over ${gift}...` };
    default:
      return j.practice
        ? { mood: "happy", text: `Practice complete! ${gift} arrived safely. A real DS goes through the same steps.` }
        : { mood: "happy", text: `Sent! Once your DS says it has the gift, pick up ${gift} from the delivery person in any ${j.game?.startsWith("IR") ? "Pokémon Center" : "Poké Mart"}.` };
  }
}
