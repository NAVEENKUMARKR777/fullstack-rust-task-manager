import { useState } from "react";
import { errorMessage } from "../api/client";
import { resetDemoData, seedUsers } from "../api/dev";
import { StatusBanner, type BannerKind } from "./StatusBanner";

type Feedback = { kind: BannerKind; message: string } | null;

/** Development-only shortcuts for the validation workflow. */
export function DemoTools() {
  const [feedback, setFeedback] = useState<Feedback>(null);
  const [busy, setBusy] = useState(false);

  const run = async (action: () => Promise<string>, pending: string) => {
    setBusy(true);
    setFeedback({ kind: "loading", message: pending });
    try {
      setFeedback({ kind: "success", message: await action() });
    } catch (e) {
      setFeedback({ kind: "error", message: errorMessage(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="card">
      <h2>Demo setup</h2>
      <p className="muted">Development endpoints for the validation workflow.</p>
      <div className="row">
        <button
          type="button"
          disabled={busy}
          onClick={() =>
            run(async () => {
              const res = await seedUsers();
              return `${res.message}: ${res.users.map((u) => `${u.full_name} (${u.role})`).join(", ")}`;
            }, "Seeding users…")
          }
        >
          Seed Admin + James Bond
        </button>
        <button
          type="button"
          className="secondary"
          disabled={busy}
          onClick={() => run(async () => (await resetDemoData()).message, "Resetting…")}
        >
          Reset tasks
        </button>
      </div>
      {feedback && <StatusBanner kind={feedback.kind}>{feedback.message}</StatusBanner>}
    </section>
  );
}
