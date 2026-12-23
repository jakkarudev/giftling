import type { Generation } from "./api";

export const games = [
  { prefix: "ADA", name: "Diamond", hue: "diamond" },
  { prefix: "APA", name: "Pearl", hue: "pearl" },
  { prefix: "CPU", name: "Platinum", hue: "platinum" },
  { prefix: "IPK", name: "HeartGold", hue: "heartgold" },
  { prefix: "IPG", name: "SoulSilver", hue: "soulsilver" },
  { prefix: "IRB", name: "Black", hue: "black" },
  { prefix: "IRA", name: "White", hue: "white" },
  { prefix: "IRE", name: "Black 2", hue: "black2" },
  { prefix: "IRD", name: "White 2", hue: "white2" },
] as const;

const others = [
  ["F", "French"],
  ["D", "German"],
  ["I", "Italian"],
  ["S", "Spanish"],
  ["J", "Japanese"],
  ["K", "Korean"],
] as const;

export const generationOf = (code: string): Generation => (code.startsWith("IR") ? 5 : 4);

/** From Black and White on, America and Europe share one English cartridge. */
export const languagesOf = (code: string) =>
  generationOf(code) === 5 ? ([["O", "English"], ...others] as const) : ([["E", "English (US)"], ["P", "English (Europe)"], ...others] as const);

/** The same language on another game's cartridge. */
export function codeFor(prefix: string, language: string) {
  const known = languagesOf(prefix).some(([letter]) => letter === language);
  return prefix + (known ? language : languagesOf(prefix)[0][0]);
}

const gameOf = (code: string) => games.find((g) => code.startsWith(g.prefix));
export const nameOf = (code: string) => gameOf(code)?.name ?? "your game";
export const hueOf = (code: string) => gameOf(code)?.hue;

/** Where the game keeps the counter for trading, and since when. */
export const terminalOf = (code: string) =>
  ({
    ADA: "the **GTS** in Jubilife City. It opens after the Coal Badge",
    APA: "the **GTS** in Jubilife City. It opens after the Coal Badge",
    CPU: "the **Global Terminal** in Jubilife City. It opens after your first badge",
    IPK: "the **Global Terminal** in Goldenrod City",
    IPG: "the **Global Terminal** in Goldenrod City",
  })[code.slice(0, 3)] ?? "the **Global Terminal** in any Pokémon Center. It opens after your first badge";
