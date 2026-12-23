import { useState } from "react";
import { api, type Snapshot } from "./api";
import type { Run } from "./App";
import { nameOf } from "./games";

/** Only for cartridges that were online before: those insist on the number they were given back then. */
export function FriendCode({ data, code, busy, run }: { data: Snapshot; code: string; busy: boolean; run: Run }) {
  const saved = data.friend_codes[code] ?? "";
  const [text, setText] = useState(saved);
  const game = nameOf(code);
  const save = (value: string) =>
    run(async () => {
      await api.setFriendCode(code, value);
      setText(value);
      return { mood: "happy", text: value ? `Got it! ${game} will be greeted with its own Friend Code.` : `The Friend Code for ${game} is forgotten.` };
    });
  return (
    <form
      className="row"
      onSubmit={(e) => {
        e.preventDefault();
        void save(text.trim());
      }}
    >
      <label className="field">
        Friend Code of your {game}
        <input value={text} onChange={(e) => setText(e.target.value)} placeholder="1234-5678-9012" inputMode="numeric" maxLength={20} spellCheck={false} />
      </label>
      <button disabled={busy || text.trim() === saved}>Save</button>
      {saved && (
        <button type="button" disabled={busy} onClick={() => void save("")}>
          Forget it
        </button>
      )}
    </form>
  );
}
