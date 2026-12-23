import { useDeferredValue, useState } from "react";
import type { Snapshot } from "./api";
import { KindIcon } from "./art";
import { Carts } from "./Carts";
import { nameOfGift, pictureOf, wordsOf } from "./contents";
import { Details } from "./Details";
import { nameOf } from "./games";
import { Picture } from "./pictures";

type Props = {
  data: Snapshot;
  code: string;
  busy: boolean;
  /** Pictures that aren't on this computer yet. */
  missing: number;
  progress: number | null;
  onPictures: () => void;
  onCode: (code: string) => void;
  onAdd: (what: "files" | "folder") => void;
  onOffer: (gift: string | null) => void;
};

const kinds = { pokemon: "Pokémon", egg: "Egg", item: "Item", special: "Special" };

export function Gifts({ data, code, busy, missing, progress, onPictures, onCode, onAdd, onOffer }: Props) {
  const [search, setSearch] = useState("");
  const [picked, setPicked] = useState<string | null>(null);
  const wanted = useDeferredValue(search.trim().toLowerCase());
  const fitting = data.gifts.filter((g) => g.codes.includes(code));
  const shown = fitting.filter((g) => wanted.split(/\s+/).every((word) => wordsOf(g).includes(word)));
  const open = fitting.find((g) => g.id === picked);

  return (
    <div className={`gifts ${open ? "with-details" : ""}`}>
      <Carts code={code} onCode={onCode} />

      <section aria-labelledby="shelf">
        <div className="bar">
          <h2 id="shelf">
            Gifts for {nameOf(code)} <span className="count">{fitting.length}</span>
          </h2>
          {fitting.length > 0 && (
            <input type="search" placeholder="Search gifts" aria-label="Search gifts" value={search} onChange={(e) => setSearch(e.target.value)} />
          )}
          <button onClick={() => onAdd("files")} disabled={busy}>
            Add files
          </button>
          <button onClick={() => onAdd("folder")} disabled={busy}>
            Add a folder
          </button>
        </div>

        <GetPictures missing={missing} progress={progress} busy={busy} onPictures={onPictures} />

        {shown.length > 0 ? (
          <ul className="cards">
            {shown.map((g) => {
              const chosen = data.offers[code] === g.id;
              return (
                <li key={g.id}>
                  <button className="card" data-kind={g.kind} data-chosen={chosen} aria-pressed={open === g} onClick={() => setPicked(open === g ? null : g.id)}>
                    <span className="ribbon">
                      No. {g.number} <span>{chosen ? "Chosen" : kinds[g.kind]}</span>
                    </span>
                    <span className="stage">
                      <Picture name={pictureOf(g)} otherwise={<KindIcon kind={g.kind} />} />
                      {g.contents.pokemon?.shiny === "always" && <span className="sparkle">Shiny</span>}
                    </span>
                    <span className="title">{g.title}</span>
                    <span className="source">
                      {nameOfGift(g) ?? g.source}
                      {g.contents.pokemon && `, Lv. ${g.contents.pokemon.level}`}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        ) : (
          <div className="empty">
            <KindIcon kind="special" />
            {fitting.length ? (
              <p>No gift matches “{search}”.</p>
            ) : data.gifts.length ? (
              <p>None of your {data.gifts.length} gifts fit this game and language. Check the language on the left, or add more.</p>
            ) : (
              <>
                <p>
                  <strong>Your collection is empty.</strong> Drop gift files or a folder anywhere in this window. It takes .myg, .pcd, .pgf and .wc5full files.
                </p>
                <p>The DLS1-Files archive on GitHub is a good place to start: its folders tell the app which language each gift is for.</p>
              </>
            )}
          </div>
        )}
      </section>
      {open && (
        <Details
          key={open.id}
          gift={open}
          code={code}
          chosen={data.offers[code] === open.id}
          busy={busy}
          onOffer={onOffer}
          onClose={() => setPicked(null)}
        />
      )}
    </div>
  );
}

/** The app has no pictures of its own: they belong to Nintendo. */
export function GetPictures({ missing, progress, busy, onPictures }: Pick<Props, "missing" | "progress" | "busy" | "onPictures">) {
  if (!missing) return null;
  return (
    <div className="offer">
      <p>
        <b>See what's inside!</b> The app can download {missing} small pictures from the PokeAPI collection on GitHub. You need the internet once;
        they stay on this computer.
      </p>
      <button className="primary" disabled={busy} onClick={onPictures}>
        {progress === null ? "Get pictures" : `Getting ${progress} of ${missing}`}
      </button>
    </div>
  );
}
