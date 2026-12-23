import { createContext, useContext, type ReactNode } from "react";
import { api } from "./api";

/** Pictures on this computer: their name in the collection, and the image itself as a `data:` address. */
export type Pictures = Record<string, string>;
export const PicturesContext = createContext<Pictures>({});

const COLLECTION = "https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/";
const AT_ONCE = 8;

export function Picture({ name, otherwise }: { name: string | null; otherwise?: ReactNode }) {
  const image = useContext(PicturesContext)[name ?? ""];
  return image ? <img className="sprite" src={image} alt="" draggable={false} /> : otherwise;
}

/** Downloads each picture once and keeps it. Returns how many the collection doesn't have. */
export async function downloadPictures(names: string[], progress: (done: number) => void) {
  const waiting = [...names];
  let [done, missing] = [0, 0];
  const worker = async () => {
    for (let name = waiting.shift(); name; name = waiting.shift()) {
      const answer = await fetch(`${COLLECTION}${name}.png`).catch(() => {
        waiting.length = 0;
        throw "Can't reach the picture collection on GitHub. Is this computer online?";
      });
      if (answer.ok) await api.savePicture(name, [...new Uint8Array(await answer.arrayBuffer())]);
      else missing++;
      progress(++done);
    }
  };
  await Promise.all(Array.from({ length: AT_ONCE }, worker));
  return missing;
}
