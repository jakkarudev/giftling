import { useDeferredValue, useState } from "react";
import { api, type Boxed, type Desk, type Plan, type Pokemon, type Snapshot } from "./api";
import type { Run, Tab } from "./App";
import { KindIcon, TradeArrows } from "./art";
import { Carts } from "./Carts";
import { abilityName, itemName, itemPicture, moveName, nameOfPokemon, natureName, pictureOfPokemon, speciesName, typesOf, wordsOfPokemon } from "./contents";
import { Firewall } from "./Firewall";
import { FriendCode } from "./FriendCode";
import { generationOf, nameOf, terminalOf } from "./games";
import { GetPictures } from "./Gifts";
import { Picture } from "./pictures";
import { Rich } from "./Rich";

type Props = {
  data: Snapshot;
  code: string;
  busy: boolean;
  missing: number;
  progress: number | null;
  run: Run;
  onPictures: () => void;
  onCode: (code: string) => void;
  onAdd: (what: "pokemon" | "folder") => void;
  onTab: (tab: Tab) => void;
  onHelp: (topic: string) => void;
};

const isStandIn = (p: Pokemon | null) => p?.nickname === "STAND-IN" && p.trainer === "POST";

/** The latest visit of this game; before its first one, there is none. */
export const deskOf = (data: Snapshot, code: string) => data.trades.desks.filter((d) => d.game === nameOf(code)).sort((a, b) => weight(b) - weight(a))[0];
const weight = (d: Desk) => (d.offered ? 2 : 0) + (d.owed.length ? 1 : 0);

/** Which of the four steps of an evolution comes next. */
const evolveStep = (desk?: Desk) => {
  const started = desk ? desk.owed.length > 0 : false;
  if (!desk?.offered) return started ? 2 : 0;
  return started ? 3 : 1;
};

export function Trade({ data, code, busy, missing, progress, run, onPictures, onCode, onAdd, onTab, onHelp }: Props) {
  const [search, setSearch] = useState("");
  const [copies, setCopies] = useState(false);
  const [picked, setPicked] = useState<string | null>(null);
  const wanted = useDeferredValue(search.trim().toLowerCase());
  const generation = generationOf(code);
  const game = nameOf(code);
  const plan = data.trades.plans[generation];
  const desk = deskOf(data, code);
  const all = data.trades.pokemon.filter((b) => b.pokemon.generation === generation);
  const away = all.filter((b) => !b.here).length;
  const shown = all.filter((b) => (copies || b.here) && wanted.split(/\s+/).every((w) => wordsOfPokemon(b.pokemon, b.from).includes(w)));
  const open = all.find((b) => b.id === picked);
  const chosen = plan.kind === "swap" ? plan.send : null;
  const setPlan = (plan: Plan) => run(() => api.setPlan(generation, plan));

  return (
    <div className={`gifts ${open ? "with-details" : ""}`}>
      <Carts
        code={code}
        onCode={(c) => {
          setPicked(null);
          onCode(c);
        }}
      />

      <section aria-labelledby="counter">
        <h2 id="counter">Trade with {game}</h2>
        <div className="modes" role="radiogroup" aria-label="What to do">
          <Mode name="Evolve by trading" checked={plan.kind === "evolve"} onChoose={() => setPlan({ kind: "evolve" })}>
            Send a Haunter, get a Gengar. Your Pokémon travels here and back, and evolves.
          </Mode>
          <Mode name="Swap with my box" checked={plan.kind === "swap"} onChoose={() => setPlan({ kind: "swap", send: null })}>
            Keep a Pokémon here, and take another one from your box into the game.
          </Mode>
        </div>

        <Counter desk={desk} plan={plan} code={code} chosen={all.find((b) => b.id === chosen)?.pokemon ?? null} />

        {data.firewall === "outdated" || data.firewall === "missing" ? <Firewall state={data.firewall} busy={busy} run={run} /> : null}
        {data.serving_on === null && (
          <div className="caution">
            <p>
              <b>Delivery is off.</b> Your DS needs the same connection as for gifts.
            </p>
            <button onClick={() => onTab("connect")}>Connect my DS</button>
          </div>
        )}
        <details className="extra" open={data.friend_codes[code] !== undefined || undefined}>
          <summary>Was this {game} online before, years ago?</summary>
          <p>
            Then it only accepts its own Friend Code. In the game, open your <b>Pal Pad</b> and type the 12 digits here. A cartridge that never
            traded over Wi-Fi doesn't need this.{" "}
            <button className="link" onClick={() => onHelp("friend-code")}>
              More about error 60000
            </button>
          </p>
          <FriendCode key={code} data={data} code={code} busy={busy} run={run} />
        </details>

        <div className="bar box-bar">
          <h2>
            Your box <span className="count">{all.length - away}</span>
          </h2>
          {away > 0 && (
            <label className="check">
              <input type="checkbox" checked={copies} onChange={(e) => setCopies(e.target.checked)} /> Show {away} {away === 1 ? "copy" : "copies"}
            </label>
          )}
          {all.length > 0 && (
            <input type="search" placeholder="Search Pokémon" aria-label="Search Pokémon" value={search} onChange={(e) => setSearch(e.target.value)} />
          )}
          <button onClick={() => onAdd("pokemon")} disabled={busy}>
            Add files
          </button>
          <button onClick={() => onAdd("folder")} disabled={busy}>
            Add a folder
          </button>
        </div>
        <GetPictures missing={missing} progress={progress} busy={busy} onPictures={onPictures} />
        {shown.length > 0 ? (
          <ul className="cards">
            {shown.map((b) => (
              <li key={b.id}>
                <Card boxed={b} chosen={chosen === b.id} open={open === b} onClick={() => setPicked(open === b ? null : b.id)} />
              </li>
            ))}
          </ul>
        ) : (
          <div className="empty">
            <KindIcon kind="pokemon" />
            {wanted ? (
              <p>No Pokémon matches “{search}”.</p>
            ) : (
              <p>
                <strong>Nobody is here yet.</strong> Pokémon you send from {game} arrive here. You can also add .pk{generation} files, for example
                from an event collection.
              </p>
            )}
          </div>
        )}
      </section>
      {open && (
        <About
          key={open.id}
          boxed={open}
          game={game}
          chosen={chosen === open.id}
          owed={data.trades.desks.some((d) => d.owed.includes(open.id))}
          busy={busy}
          onSend={(send) => setPlan({ kind: "swap", send: send ? open.id : null })}
          onExport={() =>
            run(async () => {
              const name = `${speciesName(open.pokemon.species)} Lv ${open.pokemon.level}.pk${generation}`;
              return (await api.exportPokemon(open.id, name)) ? { mood: "happy", text: "Saved a copy as a file." } : null;
            })
          }
          onRemove={() =>
            run(async () => {
              await api.removePokemon(open.id);
              setPicked(null);
            })
          }
          onClose={() => setPicked(null)}
        />
      )}
    </div>
  );
}

function Mode({ name, checked, onChoose, children }: { name: string; checked: boolean; onChoose: () => void; children: string }) {
  return (
    <label className="mode">
      <input type="radio" name="mode" checked={checked} onChange={onChoose} />
      <span>
        <b>{name}</b>
        {children}
      </span>
    </label>
  );
}

/** What lies on both sides of the counter, and what to do next in the game. */
function Counter({ desk, plan, code, chosen }: { desk: Desk | undefined; plan: Plan; code: string; chosen: Pokemon | null }) {
  const evolving = plan.kind === "evolve";
  const now = evolving ? evolveStep(desk) : desk?.offered ? 1 : 0;
  const leaving = desk?.waiting ?? (evolving ? null : chosen);
  const steps = evolving
    ? [
        `In ${nameOf(code)}, go to ${terminalOf(code)}. Choose **Trade**, and offer the Pokémon that should evolve. Ask for any Pokémon in return: it doesn't matter which.`,
        "Leave the counter and go back in. A small Pokémon called **STAND-IN** arrives in its place.",
        "Offer the **STAND-IN** the same way.",
        "Leave the counter and go back in once more. Your own Pokémon comes home and **evolves**. Then save.",
      ]
    : [
        `${chosen ? "" : "Choose a Pokémon from your box below, and click **Send to my game**. "}In ${nameOf(code)}, go to ${terminalOf(code)}. Choose **Trade**, and offer the Pokémon you want to keep here. Ask for any Pokémon in return.`,
        `${chosen || desk?.waiting ? "" : "Now choose a Pokémon from your box below. "}Leave the counter and go back in. The Pokémon from your box is waiting for you. Then save.`,
      ];
  return (
    <div className="counter">
      <div className="sides">
        <Side title={`From ${nameOf(code)}`} pokemon={desk?.offered ?? null} empty="Nothing yet" />
        <TradeArrows />
        <Side
          title={`To ${nameOf(code)}`}
          pokemon={leaving}
          empty={evolving ? (now === 0 ? "A stand-in" : now === 1 ? "A stand-in" : "Your own Pokémon") : "Nobody chosen"}
        />
      </div>
      <ol className="todo">
        {steps.map((text, i) => (
          <li key={i} className={i < now ? "past" : i === now ? "now" : ""} aria-current={i === now ? "step" : undefined}>
            <span>
              <Rich text={text} />
            </span>
          </li>
        ))}
      </ol>
    </div>
  );
}

function Side({ title, pokemon: p, empty }: { title: string; pokemon: Pokemon | null; empty: string }) {
  return (
    <div className={`side ${p ? "" : "vacant"}`}>
      <span className="side-title">{title}</span>
      <span className="stage">{p ? <Picture name={pictureOfPokemon(p)} otherwise={<KindIcon kind="pokemon" />} /> : <KindIcon kind="pokemon" />}</span>
      <b>{p ? (isStandIn(p) ? `Stand-in (${nameOfPokemon(p)})` : nameOfPokemon(p)) : empty}</b>
      {p && !isStandIn(p) && <span className="source">Lv. {p.level}</span>}
    </div>
  );
}

function Card({ boxed: { pokemon: p, from, here }, chosen, open, onClick }: { boxed: Boxed; chosen: boolean; open: boolean; onClick: () => void }) {
  return (
    <button className={`card ${here ? "" : "copy"}`} data-kind={p.egg ? "egg" : "pokemon"} data-chosen={chosen} aria-pressed={open} onClick={onClick}>
      <span className="ribbon">
        Lv. {p.level} <span>{chosen ? "Chosen" : here ? "" : "Copy"}</span>
      </span>
      <span className="stage">
        <Picture name={pictureOfPokemon(p)} otherwise={<KindIcon kind={p.egg ? "egg" : "pokemon"} />} />
        {p.shiny && <span className="sparkle">Shiny</span>}
      </span>
      <span className="title">{p.nickname ?? nameOfPokemon(p)}</span>
      <span className="source">{p.evolution.kind === "ready" ? "Evolves by trading" : nameOfPokemon(p) !== p.nickname && p.nickname ? nameOfPokemon(p) : from}</span>
    </button>
  );
}

type AboutProps = {
  boxed: Boxed;
  game: string;
  chosen: boolean;
  /** It is on its way through an evolution. */
  owed: boolean;
  busy: boolean;
  onSend: (send: boolean) => void;
  onExport: () => void;
  onRemove: () => void;
  onClose: () => void;
};

function About({ boxed, game, chosen, owed, busy, onSend, onExport, onRemove, onClose }: AboutProps) {
  const [sure, setSure] = useState(false);
  const p = boxed.pokemon;
  const name = nameOfPokemon(p);
  const sex = { male: "Male", female: "Female", none: null }[p.gender];
  return (
    <section className="details" aria-label="About this Pokémon" data-kind="pokemon">
      <div className="portrait">
        <span className="number">No. {p.species}</span>
        <button className="close" onClick={onClose} aria-label="Close">
          ×
        </button>
        <Picture name={pictureOfPokemon(p)} otherwise={<KindIcon kind={p.egg ? "egg" : "pokemon"} />} />
      </div>
      <div className="about">
        <h2>
          {name} <span className="level">Lv. {p.level}</span>
        </h2>
        <p className="chips">
          {typesOf(p.species).map((t) => (
            <span key={t} className={`type ${t}`}>
              {t}
            </span>
          ))}
          {p.shiny && <span className="type shiny">Shiny</span>}
        </p>
        {p.nickname && p.nickname !== name && <p className="card-title">“{p.nickname}”</p>}
        <Evolution of={p} />
        <button className={chosen ? "" : "primary"} disabled={busy || p.egg} onClick={() => onSend(!chosen)}>
          {chosen ? "Don't send this one" : "Send to my game"}
        </button>
        {chosen && <p className="good">Next to go to {game}</p>}
        {p.egg && <p className="fine">Eggs can't be traded this way.</p>}
        {owed && <p className="message">This one is waiting to go home and evolve. Offer the stand-in in your game to get it back.</p>}
        {!boxed.here && <p className="message">This is a copy. The Pokémon itself went to a game. Send the copy only if something went wrong.</p>}

        <dl>
          <dt>Trainer</dt>
          <dd>{[p.trainer, `ID ${String(p.trainer_id).padStart(5, "0")}`].filter(Boolean).join(", ")}</dd>
          {sex && (
            <>
              <dt>Gender</dt>
              <dd>{sex}</dd>
            </>
          )}
          <dt>Nature</dt>
          <dd>{natureName(p.nature)}</dd>
          <dt>Ability</dt>
          <dd>{abilityName(p.ability)}</dd>
          <dt>Holds</dt>
          <dd className="held">
            {p.item === null ? "Nothing" : itemName(p.item, p.generation)}
            {p.item !== null && <Picture name={itemPicture(p.item, p.generation)} />}
          </dd>
        </dl>
        <h3>Moves</h3>
        <ul className="moves">
          {p.moves.map((m) => (
            <li key={m}>{moveName(m)}</li>
          ))}
        </ul>
        <div className="actions">
          <button disabled={busy} onClick={onExport}>
            Save as a file
          </button>
          <button className={sure ? "danger" : ""} disabled={busy} onClick={() => (sure ? onRemove() : setSure(true))} onBlur={() => setSure(false)}>
            {sure ? "Delete for good?" : "Delete"}
          </button>
        </div>
        {boxed.from && <p className="fine">From {boxed.from}</p>}
      </div>
    </section>
  );
}

function Evolution({ of: p }: { of: Pokemon }) {
  const e = p.evolution;
  if (e.kind === "no") return null;
  const into = speciesName(e.into);
  const swap = p.species === 588 || p.species === 616;
  return (
    <p className="message">
      {e.kind === "ready" && !swap && `Evolves into ${into} when it is traded.`}
      {e.kind === "ready" && swap && `Evolves into ${into} when it is traded for ${speciesName(p.species === 588 ? 616 : 588)}. The stand-in is one.`}
      {e.kind === "needs" && `Evolves into ${into} by trading, if it holds ${itemName(e.item, p.generation)}.`}
      {e.kind === "blocked" && "Its Everstone stops it from evolving. Take it off first."}
    </p>
  );
}
