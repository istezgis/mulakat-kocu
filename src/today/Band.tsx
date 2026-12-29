import { useSyncExternalStore } from "react";
import type { Scope, Topic } from "../api";
import { useTexts } from "../i18n";
import { GROUPS } from "../ui";

/** Grupta bundan çok konu varsa kalanı Konular ekranında görünür. */
const SHOWN = 8;
/** Alçak pencerede grup başına bir konu: bant tek sıra kalır, sorunun altında yarıda kesilmez. Aynı sınır today.css'te. */
const SHOWN_SHORT = 1;
const SHORT = "(max-height: 860px)";

type Props = { topics: Topic[]; onStart: (scope: Scope, name?: string) => void; onAll: () => void };

/** Bugün'ün alt bandı: ölçülen konular durumuna göre üç grupta. Basınca o konunun turu açılır. */
export function Band({ topics, onStart, onAll }: Props) {
  const t = useTexts();
  const unmeasured = topics.filter((topic) => topic.state === "unmeasured").length;
  const measured = topics.length > unmeasured;
  const shown = useShort() ? SHOWN_SHORT : SHOWN;
  return (
    <section className="band" aria-label={t.nav.topics}>
      {measured && (
        <div className="band-groups">
          {GROUPS.map((state) => {
            const mine = topics.filter((topic) => topic.state === state);
            return (
              <section key={state} aria-label={t.states[state]}>
                <div className="spread">
                  <h2>{t.states[state]}</h2>
                  {state === "weak" && mine.length > 1 && (
                    <button className="quiet" onClick={() => onStart({ mode: "weak" })}>
                      {t.today.weakStart}
                    </button>
                  )}
                </div>
                {mine.length === 0 ? (
                  <p className="muted">{t.topics.emptyGroup}</p>
                ) : (
                  <ul className="chips">
                    {mine.slice(0, shown).map((topic) => (
                      <li key={topic.id}>
                        <button
                          className={`chip ${state}`}
                          aria-label={`${topic.name}: ${t.common.study}`}
                          title={topic.name}
                          onClick={() => onStart({ mode: "topics", ids: [topic.id] }, topic.name)}
                        >
                          {topic.name}
                        </button>
                      </li>
                    ))}
                    {mine.length > shown && (
                      <li>
                        <button className="chip" onClick={onAll}>
                          {t.topics.more(mine.length - shown)}
                        </button>
                      </li>
                    )}
                  </ul>
                )}
              </section>
            );
          })}
        </div>
      )}
      {unmeasured > 0 && (
        <p className="muted">
          {t.topics.unmeasured(unmeasured)}. {!measured && t.topics.hint}{" "}
          <button className="quiet" onClick={onAll}>
            {t.topics.see}
          </button>
        </p>
      )}
    </section>
  );
}

/** Pencere alçak mı. Boyut değişince yeniden çizer. */
function useShort(): boolean {
  return useSyncExternalStore(watch, () => window.matchMedia?.(SHORT).matches ?? false);
}

function watch(changed: () => void) {
  const query = window.matchMedia?.(SHORT);
  query?.addEventListener("change", changed);
  return () => query?.removeEventListener("change", changed);
}
