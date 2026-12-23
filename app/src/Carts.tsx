import { codeFor, games, languagesOf } from "./games";

/** Which cartridge is in the DS. */
export function Carts({ code, onCode }: { code: string; onCode: (code: string) => void }) {
  const language = code[3]!;
  return (
    <aside>
      <h2 id="games">Your game</h2>
      <div className="carts" role="radiogroup" aria-labelledby="games">
        {games.map((g) => (
          <label key={g.prefix} className="cart" data-game={g.hue}>
            <input type="radio" name="game" checked={code.startsWith(g.prefix)} onChange={() => onCode(codeFor(g.prefix, language))} />
            <span className="shell">
              <span className="label">{g.name}</span>
            </span>
          </label>
        ))}
      </div>
      <label className="field">
        Cartridge language
        <select value={language} onChange={(e) => onCode(code.slice(0, 3) + e.target.value)}>
          {languagesOf(code).map(([letter, name]) => (
            <option key={letter} value={letter}>
              {name}
            </option>
          ))}
        </select>
      </label>
    </aside>
  );
}
