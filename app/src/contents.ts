import type { Generation, Gift, Pokemon } from "./api";
import names from "./names.json";

const items: Record<string, string[]> = names.items;
/** Only the numbers that changed in Gen 5. */
const changed: Record<string, string[]> = names.items5;
const itemOf = (n: number, generation: Generation) => (generation === 5 ? changed[n] : undefined) ?? items[n];
export const itemName = (n: number, generation: Generation) => itemOf(n, generation)?.[0] ?? `Item ${n}`;
export const speciesName = (n: number) => names.species[n] || `Pokémon ${n}`;
export const moveName = (n: number) => names.moves[n] || `Move ${n}`;
export const natureName = (n: number) => names.natures[n]!;
export const abilityName = (n: number) => names.abilities[n] || `Ability ${n}`;
export const typesOf = (species: number) => names.types[species] ?? [];

const forms: Record<string, string> = {
  "386-1": "Attack", "386-2": "Defense", "386-3": "Speed", "479-1": "Heat", "479-2": "Wash", "479-3": "Frost", "479-4": "Fan", "479-5": "Mow",
  "487-1": "Origin", "492-1": "Sky", "641-1": "Therian", "642-1": "Therian", "645-1": "Therian", "646-1": "White", "646-2": "Black",
};
/** Forms that have a number of their own in the picture collection. */
const drawn: Record<string, number> = {
  "386-1": 10001, "386-2": 10002, "386-3": 10003, "492-1": 10006, "487-1": 10007, "479-1": 10008, "479-2": 10009, "479-3": 10010, "479-4": 10011,
  "479-5": 10012, "641-1": 10019, "642-1": 10020, "645-1": 10021, "646-2": 10022, "646-1": 10023,
};
const formed = (species: number, form: number) => {
  const name = forms[`${species}-${form}`];
  return speciesName(species) + (name ? ` (${name})` : "");
};

/** What it is, in English, whatever language the card is in. */
export function nameOfGift({ contents: { pokemon: p, item, other }, generation }: Gift) {
  if (p) return formed(p.species, p.form);
  return item !== null ? itemName(item, generation) : other;
}
export const nameOfPokemon = (p: Pokemon) => (p.egg ? `${formed(p.species, p.form)} Egg` : formed(p.species, p.form));

/** Everything someone might type to find it. */
export const wordsOf = (gift: Gift) => {
  const p = gift.contents.pokemon;
  const about = p ? [p.shiny === "always" && "shiny", typesOf(p.species), p.moves.map(moveName), p.trainer?.name] : [];
  return [gift.title, gift.number, gift.source, nameOfGift(gift), about].flat(2).filter(Boolean).join(" ").toLowerCase();
};
export const wordsOfPokemon = (p: Pokemon, from: string) =>
  [nameOfPokemon(p), p.nickname, p.trainer, from, p.shiny && "shiny", typesOf(p.species), p.moves.map(moveName)].flat().filter(Boolean).join(" ").toLowerCase();

const portrait = (species: number, form: number, shiny: boolean, generation: Generation) =>
  `pokemon/versions/${generation === 5 ? "generation-v/black-white" : "generation-iv/platinum"}/${shiny ? "shiny/" : ""}${drawn[`${species}-${form}`] ?? species}`;

/** The picture's place in the PokeAPI sprite collection, without `.png`. */
export function pictureOf({ contents: c, generation }: Gift): string | null {
  if (c.pokemon) return portrait(c.pokemon.species, c.pokemon.form, c.pokemon.shiny === "always", generation);
  if (c.item !== null) return itemPicture(c.item, generation);
  return c.pictures[0] ? portrait(c.pictures[0], 0, false, generation) : null;
}
export const pictureOfPokemon = (p: Pokemon) => portrait(p.species, p.form, p.shiny, p.generation);
export const itemPicture = (item: number, generation: Generation) => {
  const slug = itemOf(item, generation)?.[1];
  return slug ? `items/${slug}` : null;
};

export const picturesFor = (gifts: Gift[], pokemon: Pokemon[]) => [
  ...new Set(
    [
      ...gifts.flatMap((g) => [pictureOf(g), g.contents.pokemon?.item ? itemPicture(g.contents.pokemon.item, g.generation) : null]),
      ...pokemon.flatMap((p) => [pictureOfPokemon(p), p.item ? itemPicture(p.item, p.generation) : null]),
    ].filter((p) => p !== null),
  ),
];
