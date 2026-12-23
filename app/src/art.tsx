import type { GiftKind } from "./api";

/** Original drawings only: no game artwork. */
export function KindIcon({ kind }: { kind: GiftKind }) {
  return (
    <svg className={`kind kind-${kind}`} viewBox="0 0 48 48" aria-hidden="true">
      {kind === "pokemon" && (
        <g fill="currentColor">
          <ellipse cx="24" cy="31" rx="11" ry="9" />
          <ellipse cx="10" cy="21" rx="4.5" ry="6" transform="rotate(-22 10 21)" />
          <ellipse cx="19" cy="13" rx="4.5" ry="6.5" transform="rotate(-6 19 13)" />
          <ellipse cx="29" cy="13" rx="4.5" ry="6.5" transform="rotate(6 29 13)" />
          <ellipse cx="38" cy="21" rx="4.5" ry="6" transform="rotate(22 38 21)" />
        </g>
      )}
      {kind === "egg" && (
        <>
          <path d="M24 5c8 0 14 13 14 23a14 14 0 0 1-28 0C10 18 16 5 24 5z" fill="currentColor" />
          <g fill="var(--card)" opacity=".75">
            <circle cx="19" cy="18" r="3.5" />
            <circle cx="30" cy="25" r="4.5" />
            <circle cx="18" cy="33" r="3" />
          </g>
        </>
      )}
      {kind === "item" && (
        <>
          <path d="M17 16v-3a7 7 0 0 1 14 0v3" fill="none" stroke="currentColor" strokeWidth="4" />
          <path d="M12 16h24a4 4 0 0 1 4 4l1 17a5 5 0 0 1-5 5H12a5 5 0 0 1-5-5l1-17a4 4 0 0 1 4-4z" fill="currentColor" />
          <path d="M16 27h16v7H16z" fill="var(--card)" opacity=".75" />
        </>
      )}
      {kind === "special" && (
        <>
          <path d="m24 4 5.8 12.4 13.6 1.7-10 9.3 2.6 13.4L24 34.2l-12 6.6 2.6-13.4-10-9.3 13.6-1.7z" fill="currentColor" />
          <circle cx="24" cy="23" r="4.5" fill="var(--card)" opacity=".75" />
        </>
      )}
    </svg>
  );
}

/** A route like the ones between towns: a row of trees, then tall grass. Drawn in pixels so it never stretches. */
export function Scenery() {
  const tree = (x: number, y: number, s: number) => (
    <g transform={`translate(${x} ${y}) scale(${s})`}>
      <path d="M-3 30h6v10h-6z" fill="var(--trunk)" />
      <path d="M0 0 16 20H10L20 34H-20L-10 20H-16z" fill="var(--tree)" />
      <path d="M0 0 16 20H10L20 34H4L6 20H2z" fill="var(--tree-shade)" />
    </g>
  );
  return (
    <svg className="scenery" aria-hidden="true">
      <defs>
        <pattern id="trees" width="170" height="52" patternUnits="userSpaceOnUse">
          {tree(22, 10, 1)}
          {tree(62, 2, 1.2)}
          {tree(104, 12, 0.95)}
          {tree(144, 5, 1.12)}
        </pattern>
        <pattern id="grass" width="74" height="46" patternUnits="userSpaceOnUse">
          <path d="M8 18l3-9 3 9 3-11 3 11 3-8 2 8z M46 40l3-9 3 9 3-11 3 11 3-8 2 8z" fill="var(--grass)" />
        </pattern>
      </defs>
      <rect y="46" width="100%" height="100%" fill="var(--field)" />
      <rect y="58" width="100%" height="100%" fill="url(#grass)" />
      <rect width="100%" height="52" fill="url(#trees)" />
    </svg>
  );
}

export function Parcel() {
  return (
    <svg className="parcel" viewBox="0 0 48 48" aria-hidden="true">
      <rect x="8" y="21" width="32" height="22" rx="4" fill="#fff" stroke="#1b2436" strokeWidth="3" />
      <rect x="5" y="14" width="38" height="10" rx="3" fill="#fff" stroke="#1b2436" strokeWidth="3" />
      <path d="M20 14h8v29h-8z" fill="var(--ribbon)" />
      <path d="M24 14C17 2 7 7 12 12c3 2 8 2 12 2 4 0 9 0 12-2 5-5-5-10-12 2z" fill="none" stroke="var(--ribbon)" strokeWidth="4" strokeLinejoin="round" />
    </svg>
  );
}

export function Logo() {
  return (
    <svg className="logo" viewBox="0 0 48 48" aria-hidden="true">
      <rect x="8" y="21" width="32" height="21" rx="4" fill="var(--card)" stroke="var(--ink)" strokeWidth="3" />
      <rect x="5" y="14" width="38" height="10" rx="3" fill="var(--card)" stroke="var(--ink)" strokeWidth="3" />
      <path d="M21 14h6v28h-6z" fill="var(--ribbon)" />
      <path d="M24 14C17 2 7 7 12 12c3 2 8 2 12 2 4 0 9 0 12-2 5-5-5-10-12 2z" fill="none" stroke="var(--ribbon)" strokeWidth="4" strokeLinejoin="round" />
    </svg>
  );
}

/** Two arrows passing each other. */
export function TradeArrows() {
  return (
    <svg className="arrows" viewBox="0 0 48 48" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="5" strokeLinecap="round" strokeLinejoin="round">
      <path d="M7 16h32M31 7l9 9-9 9" />
      <path d="M41 34H9M17 25l-9 9 9 9" opacity=".55" />
    </svg>
  );
}
