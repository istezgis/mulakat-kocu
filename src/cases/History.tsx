import type { CaseResult } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import type { Loaded } from "../load";
import { totalOf } from "../screens/Cases";
import { Busy } from "../ui";
import { Marks } from "./Result";

export function History({ results }: { results: Loaded<CaseResult[]> }) {
  const t = useTexts();
  const day = new Intl.DateTimeFormat(t.locale, { dateStyle: "medium" });
  const { data, failure, reload } = results;
  return (
    <section className="history">
      <h2>{t.cases.history}</h2>
      {failure ? (
        <ErrorNote failure={failure} onRetry={() => void reload()} />
      ) : !data ? (
        <Busy>{t.common.loading}</Busy>
      ) : data.length === 0 ? (
        <p className="muted">{t.cases.historyEmpty}</p>
      ) : (
        <ul className="lines">
          {data.map((result, index) => (
            <li key={index}>
              <details>
                <summary>
                  <span className="summary-line">
                    <strong>{result.title}</strong>
                    <span>{t.cases.total(totalOf(result), result.marks.length * 4)}</span>
                    <span className="muted">
                      {day.format(result.at * 1000)}, {t.cases.gradedBy(result.graded_by)}
                    </span>
                  </span>
                </summary>
                <Marks marks={result.marks} byMentor={result.graded_by !== null} />
              </details>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
