import { useEffect, useState } from "react";
import { Parcel, Scenery } from "./art";
import { routes, type Journey, type Route } from "./journey";

export type Line = {
  mood: "calm" | "happy" | "sorry";
  text: string;
  action?: { label: string; run: () => void };
};

const still = window.matchMedia("(prefers-reduced-motion: reduce)");

/** Types the text out like a game does. The rest is there but invisible, so nothing jumps. */
function Typed({ text }: { text: string }) {
  const [shown, setShown] = useState(still.matches ? text.length : 0);
  useEffect(() => {
    if (still.matches) return setShown(text.length);
    setShown(0);
    const timer = window.setInterval(() => setShown((n) => (n >= text.length ? (window.clearInterval(timer), n) : n + 2)), 16);
    return () => window.clearInterval(timer);
  }, [text]);
  return (
    <span aria-hidden="true">
      {text.slice(0, shown)}
      <span className="unsaid">{text.slice(shown)}</span>
    </span>
  );
}

type Props = { route: Route; line: Line; journey: Journey | null; wrapped: boolean; practice?: () => void; onDismiss?: () => void };

export function Dialogue({ route, line, journey, wrapped, practice, onDismiss }: Props) {
  const stops = routes[journey?.route ?? route];
  return (
    <section className={`dialogue ${line.mood}`} aria-label="Guide">
      <Scenery />
      <div className="road">
        <div className="cartload" style={{ transform: `translateX(${Math.min(Math.max((journey?.at ?? 0) - 1, 0), stops.length - 1) * 100}%)` }}>
          {(wrapped || journey) && <Parcel key={journey?.at ?? 0} />}
        </div>
      </div>
      <ol className="route" aria-label="Delivery progress">
        {stops.map((s, i) => {
          const state = journey?.failed && journey.at === i ? "stuck" : journey && journey.at > i ? "done" : "ahead";
          return (
            <li key={s.label} className={state}>
              <span className="dot" />
              <span className="stop">{s.label}</span>
              <span className="sr">{{ stuck: ": stuck here", done: ": done", ahead: "" }[state]}</span>
            </li>
          );
        })}
      </ol>
      <div className="box">
        <p>
          <span className="sr" role="status">
            {line.text}
          </span>
          <Typed text={line.text} />
        </p>
        <div className="actions">
          {line.action && (
            <button className="primary" onClick={line.action.run}>
              {line.action.label}
            </button>
          )}
          {practice && <button onClick={practice}>Practice delivery</button>}
          {onDismiss && <button onClick={onDismiss}>OK</button>}
        </div>
      </div>
    </section>
  );
}
