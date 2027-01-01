/** Bir modülün içi: dersler, uygulama, sınav, yeni soru isteme, kaynaklar. */
import { useState } from "react";
import { api, type CourseExam, type CourseModule, type Failure, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { ExerciseBox } from "../exercise/ExerciseBox";
import { useExercise } from "../exercise/ExerciseContext";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { inline } from "../Prose";
import { ExternalLink, StateTag } from "../ui";

type Props = {
  module: CourseModule;
  onLesson: (id: string) => void;
  onExam: () => void;
  onChange: () => Promise<void>;
};

export function ModuleDetail({ module, onLesson, onExam, onChange }: Props) {
  const t = useTexts();
  const [failure, setFailure] = useState<Failure>();
  const mark = async (done: boolean) => {
    setFailure(undefined);
    try {
      await api.markLab(module.id, done);
      await onChange();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };
  return (
    <>
      <header className="module-head">
        <h2>{module.title}</h2>
        {module.state !== "unmeasured" && <StateTag state={module.state} />}
        <p>{inline(module.goal)}</p>
      </header>
      <section>
        <h3>{t.courses.lessons}</h3>
        <ol className="lesson-lines">
          {module.lessons.map((lesson) => (
            <li key={lesson.id}>
              <button onClick={() => onLesson(lesson.id)}>
                <strong>{lesson.title}</strong>
                <span className="muted">
                  {t.courses.minutes(lesson.minutes)}
                  {lesson.started ? `, ${t.courses.started}` : lesson.done && `, ${t.courses.done}`}
                </span>
              </button>
            </li>
          ))}
        </ol>
      </section>
      <section>
        <h3>{t.courses.exam}</h3>
        <ExamIntro exam={module.exam} onExam={onExam} />
      </section>
      <section>
        <h3>{t.courses.lab}</h3>
        <div className="panel lab">
          <p>{inline(module.lab.task)}</p>
          <div>
            <h4>{t.courses.labDone}</h4>
            <ul className="bullets">
              {module.lab.done.map((one) => (
                <li key={one}>{inline(one)}</li>
              ))}
            </ul>
          </div>
          <div>
            <h4>{t.courses.fault}</h4>
            <p>{inline(module.lab.fault)}</p>
          </div>
          <label className="check">
            <input type="checkbox" checked={module.lab_done} onChange={(event) => void mark(event.target.checked)} />
            {t.courses.labMark}
          </label>
          {failure && <ErrorNote failure={failure} />}
        </div>
      </section>
      <MoreQuestions key={module.id} title={module.title} goal={module.goal} />
      <section>
        <h3>{t.courses.sources}</h3>
        <ul className="videos">
          {module.sources.map((source) => (
            <li key={source.url}>
              <ExternalLink url={source.url}>{source.title}</ExternalLink>
            </li>
          ))}
        </ul>
      </section>
    </>
  );
}

export function ExamIntro({ exam, onExam }: { exam: CourseExam; onExam: () => void }) {
  const t = useTexts();
  const { last } = exam;
  const when = last && new Date(last.at * 1000);
  const today = when?.toDateString() === new Date().toDateString();
  return (
    <>
      <p className="muted">{t.courses.examHint(exam.questions)}</p>
      {last && when && (
        <p>
          {exam.passed && `${t.courses.passed}. `}
          {t.courses.lastExam(last.correct, last.total, when.toLocaleDateString(t.locale, { day: "numeric", month: "long" }))}
        </p>
      )}
      {today && <p className="muted">{t.courses.sameDay}</p>}
      <button className="secondary" onClick={onExam}>
        {exam.started ? t.courses.continueExam : last ? t.courses.retakeExam : t.courses.startExam}
      </button>
    </>
  );
}

/** İsteği doldurup kutuyu açar; yazdırma, kutudaki düğmeye basılınca başlar. */
export function MoreQuestions({ title, goal }: { title: string; goal: string }) {
  const t = useTexts();
  const { withMentor } = useMentor();
  const { ask, asking, change } = useExercise();
  // Kutunun yazısı ekranlar arasında ortak; başka modülün isteği burada görünmesin.
  const [mine, setMine] = useState(false);
  return (
    <section>
      <h3>{t.courses.more}</h3>
      <p className="muted">{t.courses.moreHint}</p>
      {asking && mine ? (
        <ExerciseBox />
      ) : (
        <button
          className="secondary"
          onClick={() =>
            withMentor(() => {
              change({ text: t.courses.request(title, goal) });
              ask(true);
              setMine(true);
            })
          }
        >
          {t.courses.write}
        </button>
      )}
    </section>
  );
}
