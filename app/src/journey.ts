import { useEffect, useRef, useState } from "react";
import { api, type DsStep, type StepKind } from "./api";

type Stop = { kinds: StepKind[]; label: string };
const start: Stop[] = [
  { kinds: ["dns"], label: "DS found" },
  { kinds: ["connectiontest"], label: "Connected" },
  { kinds: ["login", "profile", "findserver"], label: "Logged in" },
];
export type Route = "gift" | "trade";
export const routes: Record<Route, Stop[]> = {
  gift: [...start, { kinds: ["giftcount", "giftlist"], label: "Gift found" }, { kinds: ["download"], label: "Delivered" }],
  trade: [
    ...start,
    { kinds: ["tradeopen", "tradesearch", "tradeoffer", "tradewait", "tradeanswer", "tradeback", "trade"], label: "At the counter" },
    { kinds: ["tradedone"], label: "Traded" },
  ],
};
const LAST = 5;

/** How far the DS has come: `at` stops reached, or stuck at that stop. */
export type Journey = {
  route: Route | null;
  at: number;
  practice: boolean;
  failed: DsStep | null;
  gift: string;
  game: string | null;
  /** The latest thing that happened at the counter. */
  trade: DsStep | null;
};

const QUIET = 60_000;
/** The real exchange takes a blink; each stop is shown this long so it can be followed. */
const PACE = 420;

function advance(before: Journey | null, step: DsStep): Journey | null {
  const route = step.kind.startsWith("trade") ? "trade" : routes.gift.slice(3).some((s) => s.kinds.includes(step.kind)) ? "gift" : null;
  const stop = routes[route ?? "gift"].findIndex((s) => s.kinds.includes(step.kind));
  // Something the server didn't understand: the DS is left hanging, so say so where it happened.
  if (stop < 0) return step.ok || !before || before.at === LAST ? before : { ...before, failed: step };
  const ended = before?.at === LAST;
  const over = !before || before.failed || ended || before.practice !== step.practice;
  // Console lookups go on all the way through; only one after the end begins a new visit. Trades can follow each other.
  if (ended && stop > 1 && route !== "trade") return before;
  // A trade is made of many lookups. They don't take back what was reached.
  if (before && !over && before.trade && !route && step.ok) return before;
  if (ended && before.trade && !route) return before;
  const journey: Journey = over ? { route: null, at: 0, practice: step.practice, failed: null, gift: "", game: null, trade: null } : before;
  return {
    ...journey,
    route: route ?? journey.route,
    at: step.ok ? Math.max(route === "trade" ? 0 : journey.at, stop + 1) : stop,
    failed: step.ok ? null : step,
    gift: route === "gift" && step.ok ? step.detail : journey.gift,
    game: step.game ?? journey.game,
    trade: route === "trade" ? step : journey.trade,
  };
}

export function useJourney() {
  const [journey, setJourney] = useState<Journey | null>(null);
  const waiting = useRef<DsStep[]>([]);
  const current = useRef<Journey | null>(null);
  const clear = () => {
    current.current = null;
    setJourney(null);
  };
  useEffect(() => {
    let timer: number | undefined;
    let quiet: number | undefined;
    const show = () => {
      const step = waiting.current.shift();
      timer = undefined;
      if (!step) return;
      const before = current.current;
      const next = advance(before, step);
      current.current = next;
      setJourney(next);
      // Steps that change nothing visible don't need their moment.
      timer = window.setTimeout(show, next?.at === before?.at && !next?.failed ? 0 : PACE);
    };
    const stop = api.onStep((step) => {
      waiting.current.push(step);
      timer ??= window.setTimeout(show, 0);
      window.clearTimeout(quiet);
      quiet = window.setTimeout(clear, QUIET);
    });
    return () => {
      stop();
      window.clearTimeout(timer);
      window.clearTimeout(quiet);
    };
  }, []);
  return [journey, clear] as const;
}
