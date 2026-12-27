import type { Overview } from "../api";
import { useTexts } from "../i18n";

/** Emin olup yanlış yapılan sorular. Yoksa bölüm hiç görünmez. */
export function Traps({ traps }: { traps: Overview["traps"] }) {
  const t = useTexts();
  if (traps.length === 0) return null;
  return (
    <section>
      <h2>{t.score.traps}</h2>
      <p className="muted">{t.score.trapsHint}</p>
      <ul className="lines">
        {traps.slice(0, 5).map((trap) => (
          <li key={trap.question}>
            <details>
              <summary>{trap.question}</summary>
              <p className="muted">{trap.explain}</p>
            </details>
          </li>
        ))}
      </ul>
    </section>
  );
}
