import type { Api, Boxed, Contents, DsStep, Gift, Pokemon, Snapshot, StepKind } from "./api";

const all = ["CPUE", "ADAE", "APAE", "CPUP"];
const nothing: Contents = { pokemon: null, item: null, other: null, message: "Thank you for playing! Be sure to save your game after you pick up your gift at a Poké Mart.", pictures: [], once: true };
const pokemon = (species: number, more: Partial<NonNullable<Contents["pokemon"]>> = {}): Contents => ({
  ...nothing,
  pokemon: { species, form: 0, level: 50, item: 234, moves: [105, 240, 58, 56], shiny: "never", nature: null, ability: null, hidden_ability: false, trainer: { name: "VGC09", id: 5089 }, ...more },
});
const gift = (number: number, title: string, kind: Gift["kind"], contents: Contents, codes = all): Gift => ({
  id: `g${number}${title}`,
  title,
  number,
  kind,
  contents,
  generation: codes[0]!.startsWith("IR") ? 5 : 4,
  source: `${number}dpp.myg`,
  codes,
});
const start = new URLSearchParams(location.search);
const mon = (species: number, more: Partial<Pokemon> = {}): Pokemon => ({
  generation: 4, species, form: 0, nickname: null, level: 34, gender: "female", shiny: false, egg: false, item: null, moves: [247, 109, 95, 101],
  nature: 3, ability: 26, trainer: "DAWN", trainer_id: 41203, evolution: { kind: "no" }, ...more,
});
const boxed = (id: string, pokemon: Pokemon, more: Partial<Boxed> = {}): Boxed => ({ id, pokemon, from: "Platinum", at: 1766450000, here: true, ...more });
const haunter = mon(93, { nickname: "SPOOKY", evolution: { kind: "ready", into: 94 } });
const standIn = mon(399, { nickname: "STAND-IN", trainer: "POST", level: 5 });
const box = [
  boxed("a", haunter),
  boxed("b", mon(95, { item: 229, evolution: { kind: "blocked", into: 208 } })),
  boxed("c", mon(123, { evolution: { kind: "needs", into: 212, item: 233 }, item: 270 })),
  boxed("d", mon(150, { level: 100, shiny: true, gender: "none", trainer: "WWWWWWW" }), { from: "0099 DPPtHGSS - A very long event file name (ENG).pk4" }),
  boxed("e", mon(67), { here: false }),
  boxed("f", mon(588, { generation: 5, evolution: { kind: "ready", into: 589 } })),
];
let state: Snapshot = {
  gifts: start.has("empty")
    ? []
    : [
        gift(18, "Get Movie Shaymin!", "pokemon", pokemon(492)),
        gift(20, "TRU Arceus", "pokemon", pokemon(493, { level: 100, item: 50, trainer: { name: "TRU", id: 11079 } })),
        gift(154, "Wow! Shiny Milotic!", "pokemon", pokemon(350, { shiny: "always", nature: 15, ability: 63 })),
        gift(68, "Manaphy Egg", "egg", { ...nothing, other: "Manaphy Egg", pictures: [490] }),
        gift(201, "Pokétch Stopwatch", "special", { ...nothing, other: "Stopwatch (Pokétch app)" }),
        gift(203, "Azure Flute", "special", { ...nothing, item: 455 }),
        gift(24, "Member Card", "special", { ...nothing, item: 454 }),
        gift(65, "An unusually long gift title that just keeps going and going", "pokemon", pokemon(386, { form: 2, trainer: null })),
        gift(110, "Mew is here!", "pokemon", pokemon(151, { trainer: { name: null, id: 6 } })),
        gift(32, "Liberty Pass", "item", { ...nothing, item: 626 }, ["IRBO", "IRAO"]),
        gift(129, "Meloetta's song", "pokemon", pokemon(648, { nature: null, hidden_ability: true, moves: [] }), ["IRBO", "IRAO", "IREO", "IRDO"]),
        gift(111, "Celebi", "pokemon", pokemon(251, { item: null, moves: [215] })),
      ],
  offers: {},
  networks: [
    { name: "Wi-Fi", ip: "192.168.1.20" },
    { name: "Ethernet", ip: "10.0.0.4" },
  ],
  has_certificate: start.has("cert"),
  serving_on: null,
  warnings: [],
  friend_codes: {},
  trades: {
    plans: { 4: { kind: start.has("evolve") ? "evolve" : "swap", send: null }, 5: { kind: "swap", send: null } },
    desks: start.has("evolve") ? [{ generation: 4, game: "Platinum", offered: start.get("evolve") ? haunter : null, waiting: start.get("evolve") === "2" ? standIn : null, owed: start.get("evolve") ? [] : ["a"] }] : [],
    pokemon: start.has("empty") ? [] : box,
  },
  firewall: start.has("old") ? "outdated" : start.has("cert") ? "allowed" : "missing",
};
const saved: Record<string, string> = {};
const listeners = new Set<(s: DsStep) => void>();
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const pretend: Api = {
  snapshot: async () => structuredClone(state),
  importGifts: async () => ({ added: 0, already_there: 0, refused: [["photo.myg", "This isn't a gift file."]] }),
  offerGift: async (code, id) => {
    const offers = { ...state.offers };
    if (id) offers[code] = id;
    else delete offers[code];
    state = { ...state, offers };
  },
  importPokemon: async () => ({ added: 2, already_there: 0, refused: [] }),
  setPlan: async (generation, plan) => void (state = { ...state, trades: { ...state.trades, plans: { ...state.trades.plans, [generation]: plan } } }),
  removePokemon: async (id) => void (state = { ...state, trades: { ...state.trades, pokemon: state.trades.pokemon.filter((b) => b.id !== id) } }),
  exportPokemon: async () => true,
  setFriendCode: async (code, text) => {
    if (text && text.replace(/\D/g, "").length !== 12) throw "A Friend Code has 12 digits, like 1234-5678-9012.";
    const { [code]: _, ...others } = state.friend_codes;
    state = { ...state, friend_codes: text ? { ...others, [code]: text } : others };
  },
  importCertificate: async () => void (state = { ...state, has_certificate: true }),
  startServer: async (ip) => {
    if (start.has("busy")) throw "Can't open port 53 (DNS): another program is already using it.";
    state = { ...state, serving_on: ip };
  },
  stopServer: async () => void (state = { ...state, serving_on: null }),
  allowThroughFirewall: async () => void (state = { ...state, firewall: "allowed" }),
  pictures: async () => structuredClone(saved),
  savePicture: async (name, image) => void (saved[name] = `data:image/png;base64,${btoa(String.fromCharCode(...image))}`),
  practice: async (code) => {
    if (start.has("trade")) {
      for (const [kind, detail] of [["dns", "nas"], ["connectiontest", ""], ["login", ""], ["profile", ""], ["tradeopen", ""], ["tradeoffer", "#93"], ["tradeanswer", "#399"], ["tradedone", "#399"], ["dns", "x"], ["tradeopen", ""]] as [StepKind, string][]) {
        listeners.forEach((f) => f({ from: "192.168.1.9", practice: false, kind, ok: true, detail, game: "CPU" }));
        await wait(700);
      }
      return 0;
    }
    const kinds: StepKind[] = ["dns", "connectiontest", "login", "findserver", "giftcount", "giftlist", "download"];
    const detail = state.gifts.find((g) => g.id === state.offers[code])?.title ?? "";
    for (const kind of kinds) {
      listeners.forEach((f) => f({ from: "127.0.0.1", practice: true, kind, ok: true, detail, game: code }));
      await wait(5);
    }
    return 936;
  },
  pick: async () => ["somewhere"],
  onStep: (f) => (listeners.add(f), () => void listeners.delete(f)),
  onDrop: () => () => {},
};
