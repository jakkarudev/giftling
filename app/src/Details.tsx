import type { Gift } from "./api";
import { KindIcon } from "./art";
import { abilityName, itemName, itemPicture, moveName, nameOfGift, natureName, pictureOf, typesOf } from "./contents";
import { nameOf } from "./games";
import { Picture } from "./pictures";

type Props = { gift: Gift; code: string; chosen: boolean; busy: boolean; onOffer: (gift: string | null) => void; onClose: () => void };

/** One gift up close, like the summary screen in the games. */
export function Details({ gift, code, chosen, busy, onOffer, onClose }: Props) {
  const c = gift.contents;
  const p = c.pokemon;
  const name = nameOfGift(gift);
  return (
    <section className="details" aria-label="About this gift" data-kind={gift.kind}>
      <div className="portrait">
        <span className="number">No. {gift.number}</span>
        <button className="close" onClick={onClose} aria-label="Close">
          ×
        </button>
        <Picture name={pictureOf(gift)} otherwise={<KindIcon kind={gift.kind} />} />
      </div>

      <div className="about">
        <h2>
          {name ?? gift.title} {p && <span className="level">Lv. {p.level}</span>}
        </h2>
        {p && (
          <p className="chips">
            {typesOf(p.species).map((t) => (
              <span key={t} className={`type ${t}`}>
                {t}
              </span>
            ))}
            {p.shiny === "always" && <span className="type shiny">Shiny</span>}
          </p>
        )}
        {name && name !== gift.title && <p className="card-title">“{gift.title}”</p>}

        <button className={chosen ? "" : "primary"} disabled={busy} onClick={() => onOffer(chosen ? null : gift.id)}>
          {chosen ? "Don't send this one" : "Send this gift"}
        </button>
        {chosen && <p className="good">Chosen for {nameOf(code)}</p>}

        {p && (
          <>
            <dl>
              <dt>Trainer</dt>
              <dd>
                {p.trainer ? [p.trainer.name, `ID ${String(p.trainer.id).padStart(5, "0")}`].filter(Boolean).join(", ") : "You"}
              </dd>
              <dt>Nature</dt>
              <dd>{p.nature === null ? "Random" : natureName(p.nature)}</dd>
              {(p.ability !== null || p.hidden_ability) && (
                <>
                  <dt>Ability</dt>
                  <dd>{p.ability !== null ? abilityName(p.ability) : "Its hidden ability"}</dd>
                </>
              )}
              <dt>Holds</dt>
              <dd className="held">
                {p.item === null ? "Nothing" : itemName(p.item, gift.generation)}
                {p.item !== null && <Picture name={itemPicture(p.item, gift.generation)} />}
              </dd>
            </dl>
            <h3>Moves</h3>
            <ul className="moves">
              {p.moves.length ? p.moves.map((m) => <li key={m}>{moveName(m)}</li>) : <li>Those of its level</li>}
            </ul>
          </>
        )}

        {c.message && (
          <>
            <h3>On the card</h3>
            <p className="message">{c.message}</p>
          </>
        )}
        <p className="fine">
          {c.once && "Can be received once per save. "}
          File: {gift.source}
        </p>
      </div>
    </section>
  );
}
