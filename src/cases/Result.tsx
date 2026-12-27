import type { Case, CaseResult, Mark } from "../api";
import { useTexts } from "../i18n";
import { totalOf } from "../screens/Cases";
import { TopicName } from "../ui";

/** Puanlanmış cevap: ölçüt ölçüt puan, cevaptan alıntı, eksik ve örnek güçlü cevap. */
export function Result({ result, item, onAgain }: { result: CaseResult; item: Case; onAgain: () => void }) {
  const t = useTexts();
  return (
    <section>
      <h3 className="case-total">{t.cases.total(totalOf(result), result.marks.length * 4)}</h3>
      <p className="muted">{t.cases.gradedBy(result.graded_by)}</p>
      <Marks marks={result.marks} item={item} byMentor={result.graded_by !== null} />
      <h3>{t.cases.strong}</h3>
      <p className="prose">{item.strong_answer}</p>
      <button className="secondary" onClick={onAgain}>
        {t.cases.again}
      </button>
    </section>
  );
}

type MarksProps = { marks: Mark[]; item?: Case; byMentor: boolean };

export function Marks({ marks, item, byMentor }: MarksProps) {
  const t = useTexts();
  return (
    <ul className="lines">
      {marks.map((mark) => {
        const expected = item?.rubric.find((criterion) => criterion.name === mark.name)?.expect;
        return (
          <li key={mark.name} className="mark-row">
            <div className="spread">
              <h4>{mark.topic ? <TopicName id={mark.topic} name={mark.name} /> : mark.name}</h4>
              <span className="mark-points">{t.cases.points(mark.points)}</span>
            </div>
            <dl className="facts">
              {expected && (
                <>
                  <dt>{t.cases.expected}</dt>
                  <dd>{expected}</dd>
                </>
              )}
              {/* Alıntı ve eksik mentorun okumasından gelir; kendi puanlayanda yoktur. */}
              {byMentor && (
                <>
                  <dt>{t.cases.quote}</dt>
                  <dd>{mark.quote ? <q>{mark.quote}</q> : t.cases.noQuote}</dd>
                </>
              )}
              {mark.missing && (
                <>
                  <dt>{t.cases.missing}</dt>
                  <dd className={byMentor ? "mentor-text" : undefined}>{mark.missing}</dd>
                </>
              )}
            </dl>
          </li>
        );
      })}
    </ul>
  );
}
