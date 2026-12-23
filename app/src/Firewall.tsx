import { api, type Snapshot } from "./api";
import type { Run } from "./App";

/** Windows keeps a DS out without saying so. Shows nothing on systems where the app can't tell. */
export function Firewall({ state, busy, run }: { state: Snapshot["firewall"]; busy: boolean; run: Run }) {
  if (state === "unknown") return null;
  if (state === "allowed") return <p className="good">Windows Firewall lets your DS in</p>;
  return (
    <div className="caution">
      <p>
        {state === "outdated" ? (
          <>
            <b>Windows Firewall needs an update for trading and Black and White.</b> They use two more connections than before.
          </>
        ) : (
          <b>Windows Firewall is keeping your DS out.</b>
        )}{" "}
        The app can fix this. Windows will ask for permission: choose <b>Yes</b>.
      </p>
      <button
        className="primary"
        disabled={busy}
        onClick={() =>
          run(async () => {
            await api.allowThroughFirewall();
            return { mood: "happy", text: "Windows Firewall lets your DS in now." };
          })
        }
      >
        Let my DS in
      </button>
    </div>
  );
}
