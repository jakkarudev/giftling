import { useEffect, useRef, useState } from "react";
import type { Snapshot } from "./api";
import type { Run, Tab } from "./App";
import { Firewall } from "./Firewall";
import { FriendCode } from "./FriendCode";
import { Rich, Steps } from "./Rich";
import { groups, matches, topics, type Topic } from "./topics";

const signs = [
  ["blocked", "Nothing moves, or it stops at DS found"],
  ["login", "It gets stuck at Logged in"],
  ["no-gift", "It gets stuck at Gift found"],
  ["frozen", "The game hangs"],
  ["delivered-nothing", "It says delivered, but I have nothing"],
  ["trade-refused", "A trade doesn't work"],
] as const;

type Props = { data: Snapshot; code: string; busy: boolean; run: Run; open: string | null; onOpen: (id: string | null) => void; onTab: (tab: Tab) => void };

export function Help({ data, code, busy, run, open, onOpen, onTab }: Props) {
  const [search, setSearch] = useState("");
  const found = topics.filter((t) => matches(t, search));
  const page = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (open) page.current?.querySelector(`#help-${open}`)?.scrollIntoView({ block: "start" });
  }, [open]);

  const jump = (id: string) => {
    setSearch("");
    onOpen(id);
  };

  return (
    <div className="help" ref={page}>
      <section className="find">
        <label className="field">
          Error code or a few words
          <input
            type="search"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="52100, password, stuck..."
            spellCheck={false}
          />
        </label>
        {!search.trim() && (
          <>
            <h2>Where does the parcel stop?</h2>
            <div className="signs">
              {signs.map(([id, label]) => (
                <button key={id} onClick={() => jump(id)}>
                  {label}
                </button>
              ))}
            </div>
          </>
        )}
      </section>

      {found.length === 0 && (
        <div className="empty">
          <strong>Nothing here about “{search.trim()}”.</strong>
          <span>Clear the search and look at where the parcel stops. That narrows it down even without the code.</span>
          <button onClick={() => setSearch("")}>Clear search</button>
        </div>
      )}
      {groups.map(({ name, topics }) => {
        const shown = topics.filter((t) => found.includes(t));
        return (
          shown.length > 0 && (
            <section key={name}>
              <h2>{name}</h2>
              {shown.map((t) => (
                <Entry key={t.id} topic={t} open={open === t.id || found.length === 1} onToggle={() => onOpen(open === t.id ? null : t.id)}>
                  {t.offers === "firewall" && <Firewall state={data.firewall} busy={busy} run={run} />}
                  {t.offers === "friendcode" && <FriendCode key={code} data={data} code={code} busy={busy} run={run} />}
                  {t.offers === "trade" && <button onClick={() => onTab("trade")}>Go to Trade</button>}
                  {t.offers === "setup" && <button onClick={() => onTab("connect")}>Go to Connect your DS</button>}
                  {t.offers === "gifts" && <button onClick={() => onTab("gifts")}>Go to Gifts</button>}
                </Entry>
              ))}
            </section>
          )
        );
      })}
      {!search.trim() && (
        <section className="about-app">
          <h2>Found a problem?</h2>
          <p>
            Giftling has only been tested on a real DS with English copies of <b>Diamond</b> (gifts and trading) and <b>SoulSilver</b> (gifts). Every
            other game has only been tried with a simulated DS.
          </p>
          <p>
            If something goes wrong, please open an issue at <b>github.com/jakkarudev/giftling/issues</b>. Say which game, language and DS you have,
            where it stopped, and the error code. Never attach your certificate or a save file.
          </p>
        </section>
      )}
      {!search.trim() && (
        <section className="about-app">
          <h2>About Giftling</h2>
          <p>
            Nintendo closed the online service for DS games on 20 May 2014. Giftling is a free fan project that preserves what stopped working with
            it, for people who own the games.
          </p>
          <p>
            It isn't affiliated with or endorsed by Nintendo, The Pokémon Company, Creatures Inc. or GAME FREAK. Their names and characters belong to
            them. The app comes without games, gift files, sprites or certificates.
          </p>
          <p>Copyright (C) 2026 jakkarudev. Free software under the GNU General Public License, version 3, without any warranty.</p>
        </section>
      )}
    </div>
  );
}

function Entry({ topic: t, open, onToggle, children }: { topic: Topic; open: boolean; onToggle: () => void; children: React.ReactNode }) {
  return (
    <article id={`help-${t.id}`}>
      <h3>
        <button aria-expanded={open} onClick={onToggle}>
          <span>{t.title}</span>
          {t.codes?.map((c) => (
            <span key={c} className="code">
              {c}
            </span>
          ))}
        </button>
      </h3>
      {open && (
        <div className="answer">
          <p>
            <Rich text={t.why} />
          </p>
          <Steps of={t.fix} />
          {t.caution && (
            <div className="caution">
              <p>
                <b>Careful:</b> <Rich text={t.caution} />
              </p>
            </div>
          )}
          {children}
        </div>
      )}
    </article>
  );
}
