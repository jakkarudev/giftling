import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";

export type Generation = 4 | 5;
export type GiftKind = "pokemon" | "egg" | "item" | "special";
export type Contents = {
  pokemon: {
    species: number;
    form: number;
    level: number;
    item: number | null;
    moves: number[];
    shiny: "always" | "never" | "chance";
    nature: number | null;
    ability: number | null;
    hidden_ability: boolean;
    trainer: { name: string | null; id: number } | null;
  } | null;
  item: number | null;
  other: string | null;
  message: string | null;
  pictures: number[];
  once: boolean;
};
export type Gift = { id: string; title: string; number: number; kind: GiftKind; contents: Contents; generation: Generation; source: string; codes: string[] };
export type Pokemon = {
  generation: Generation;
  species: number;
  form: number;
  nickname: string | null;
  level: number;
  gender: "male" | "female" | "none";
  shiny: boolean;
  egg: boolean;
  item: number | null;
  moves: number[];
  nature: number;
  ability: number;
  trainer: string | null;
  trainer_id: number;
  evolution: { kind: "no" } | { kind: "ready" | "blocked"; into: number } | { kind: "needs"; into: number; item: number };
};
/** `here` is false for the copy that stays behind when one went to a game. */
export type Boxed = { id: string; pokemon: Pokemon; from: string; at: number; here: boolean };
export type Plan = { kind: "swap"; send: string | null } | { kind: "evolve" };
export type Desk = { generation: Generation; game: string | null; offered: Pokemon | null; waiting: Pokemon | null; owed: string[] };
export type Trades = { plans: Record<Generation, Plan>; desks: Desk[]; pokemon: Boxed[] };
export type Snapshot = {
  gifts: Gift[];
  offers: Record<string, string>;
  networks: { name: string; ip: string }[];
  has_certificate: boolean;
  serving_on: string | null;
  warnings: string[];
  /** By game code. */
  friend_codes: Record<string, string>;
  trades: Trades;
  firewall: "unknown" | "missing" | "blocked" | "outdated" | "allowed";
};
export type ImportReport = { added: number; already_there: number; refused: [string, string][] };
export type StepKind =
  | "dns"
  | "connectiontest"
  | "login"
  | "findserver"
  | "giftcount"
  | "giftlist"
  | "download"
  | "profile"
  | "online"
  | "tradeopen"
  | "tradesearch"
  | "tradeoffer"
  | "tradewait"
  | "tradeanswer"
  | "tradedone"
  | "tradeback"
  | "trade"
  | "unknown";
export type DsStep = { from: string; practice: boolean; kind: StepKind; ok: boolean; detail: string; game: string | null };

export type Api = {
  snapshot(): Promise<Snapshot>;
  importGifts(paths: string[]): Promise<ImportReport>;
  offerGift(code: string, gift: string | null): Promise<void>;
  importPokemon(paths: string[]): Promise<ImportReport>;
  setPlan(generation: Generation, plan: Plan): Promise<void>;
  removePokemon(id: string): Promise<void>;
  /** Asks where, and saves it there. False when the question was cancelled. */
  exportPokemon(id: string, name: string): Promise<boolean>;
  setFriendCode(code: string, text: string): Promise<void>;
  importCertificate(path: string, password: string): Promise<void>;
  startServer(ip: string): Promise<void>;
  stopServer(): Promise<void>;
  allowThroughFirewall(): Promise<void>;
  /** Pictures already on this computer, as `data:` addresses. */
  pictures(): Promise<Record<string, string>>;
  savePicture(name: string, image: number[]): Promise<void>;
  practice(code: string): Promise<number>;
  pick(what: "files" | "folder" | "pokemon" | "certificate"): Promise<string[]>;
  onStep(f: (step: DsStep) => void): () => void;
  onDrop(hover: (over: boolean) => void, drop: (paths: string[]) => void): () => void;
};

/** Tauri hands back the "stop listening" function later; this makes it usable at once. */
const later = (stop: Promise<() => void>) => () => void stop.then((f) => f());

const real: Api = {
  snapshot: () => invoke("snapshot"),
  importGifts: (paths) => invoke("import_gifts", { paths }),
  offerGift: (code, gift) => invoke("offer_gift", { code, gift }),
  importPokemon: (paths) => invoke("import_pokemon", { paths }),
  setPlan: (generation, plan) => invoke("set_plan", { generation, plan }),
  removePokemon: (id) => invoke("remove_pokemon", { id }),
  async exportPokemon(id, name) {
    const extension = name.split(".").pop()!;
    const path = await save({ defaultPath: name, filters: [{ name: "Pokémon", extensions: [extension] }] });
    if (path) await invoke("export_pokemon", { id, path });
    return path !== null;
  },
  setFriendCode: (code, text) => invoke("set_friend_code", { code, text }),
  importCertificate: (path, password) => invoke("import_certificate", { path, password }),
  startServer: (ip) => invoke("start_server", { ip }),
  stopServer: () => invoke("stop_server"),
  allowThroughFirewall: () => invoke("allow_through_firewall"),
  pictures: () => invoke("pictures"),
  savePicture: (name, image) => invoke("save_picture", { name, image }),
  practice: (code) => invoke("practice", { code }),
  async pick(what) {
    const filters = {
      files: [{ name: "Gifts", extensions: ["myg", "pcd", "pgf", "wc5", "wc5full", "bin"] }],
      pokemon: [{ name: "Pokémon", extensions: ["pk4", "pk5"] }],
      certificate: [{ name: "Wii certificate", extensions: ["p12"] }],
      folder: [],
    }[what];
    const picked = await open({ directory: what === "folder", multiple: what === "files" || what === "pokemon", filters });
    return picked === null ? [] : [picked].flat();
  },
  onStep: (f) => later(listen<DsStep>("ds-step", (e) => f(e.payload))),
  onDrop: (hover, drop) =>
    later(
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        hover(payload.type === "enter" || payload.type === "over");
        if (payload.type === "drop") drop(payload.paths);
      }),
    ),
};

/** In a plain browser during development there is no backend, so a stand-in answers. Never part of the built app. */
export const api: Api =
  import.meta.env.DEV && !("__TAURI_INTERNALS__" in window) ? (await import("./pretend-backend")).pretend : real;
