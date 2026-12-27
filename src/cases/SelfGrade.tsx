import { useId, useState } from "react";
import { api, type Case, type CaseResult, type Failure, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";

const POINTS = [0, 1, 2, 3, 4];

/** Mentorsuz puanlama: kullanıcı cevabını ölçütlerle ve örnek cevapla karşılaştırır. */
export function SelfGrade(props: { item: Case; job: number | null; onGraded: (result: CaseResult) => void }) {
  const { item, job, onGraded } = props;
  const t = useTexts();
  const name = useId();
  const [points, setPoints] = useState<(number | undefined)[]>(() => item.rubric.map(() => undefined));
  const [saving, setSaving] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  const complete = points.filter((point) => point !== undefined);

  const save = async () => {
    setSaving(true);
    setFailure(undefined);
    try {
      onGraded(await api.saveCaseResult(item.id, job, complete));
    } catch (error) {
      setFailure(toFailure(error));
      setSaving(false);
    }
  };

  return (
    <section>
      <h3>{t.cases.self}</h3>
      <p className="muted">{t.cases.selfHint}</p>
      <ul className="lines">
        {item.rubric.map((criterion, index) => (
          <li key={criterion.name} className="criterion">
            <div>
              <h4>{criterion.name}</h4>
              <p>{criterion.expect}</p>
            </div>
            <fieldset className="choice points-choice">
              <legend className="hidden-text">{t.cases.pointsFor(criterion.name)}</legend>
              <div>
                {POINTS.map((point) => (
                  <label key={point}>
                    <input
                      type="radio"
                      name={`${name}${index}`}
                      checked={points[index] === point}
                      onChange={() => setPoints((now) => now.map((old, i) => (i === index ? point : old)))}
                    />
                    <span>{point}</span>
                  </label>
                ))}
              </div>
            </fieldset>
          </li>
        ))}
      </ul>
      <h3>{t.cases.strong}</h3>
      <p className="prose">{item.strong_answer}</p>
      {failure && <ErrorNote failure={failure} />}
      <button
        className="primary"
        disabled={saving || complete.length < item.rubric.length}
        onClick={() => void save()}
      >
        {t.cases.selfSave}
      </button>
    </section>
  );
}
