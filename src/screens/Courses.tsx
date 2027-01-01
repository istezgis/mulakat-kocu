/** Eğitimler: dört yol, yolun modülleri, seçilen modülün içi. Ders ve sınav bütün ekranı kaplar. */
import { useEffect, useState } from "react";
import { api, type CoursePath, type Settings } from "../api";
import { ErrorNote } from "../ErrorNote";
import { Exam } from "../courses/Exam";
import { LessonPlayer } from "../courses/LessonPlayer";
import { ExamIntro, ModuleDetail, MoreQuestions } from "../courses/ModuleDetail";
import { useTexts } from "../i18n";
import { useLoad } from "../load";
import { inline } from "../Prose";
import { Busy, StateTag } from "../ui";

type Open = { at: "list" } | { at: "lesson"; id: string } | { at: "exam"; id: string; title: string };
/** Yolun sırasındaki ilk bitmemiş iş. */
type Step = { at: "lesson" | "exam"; id: string; title: string; module: string; started?: boolean };
const FINAL = "final";

export function Courses({ settings, active }: { settings: Settings; active: boolean }) {
  const t = useTexts();
  const courses = useLoad(api.courses);
  const [chosen, setChosen] = useState<string>();
  const [picked, setPicked] = useState<string>();
  const [open, setOpen] = useState<Open>({ at: "list" });

  // Yeni motorlarda `scrollTo` söz döndürür; etkiden dışarı verilmez.
  useEffect(() => {
    window.scrollTo(0, 0);
  }, [open]);

  if (!courses.data) {
    return courses.failure ? (
      <ErrorNote failure={courses.failure} onRetry={() => void courses.reload()} />
    ) : (
      <Busy>{t.common.loading}</Busy>
    );
  }
  const paths = courses.data;
  const path = paths.find((one) => one.id === chosen) ?? paths[0];
  if (!path) return null;
  const next = nextOf(path, t.courses.final);
  const start = (step: Step) => {
    setPicked(step.module);
    setOpen(step.at === "lesson" ? { at: "lesson", id: step.id } : { at: "exam", id: step.id, title: step.title });
  };
  const leave = () => {
    setOpen({ at: "list" });
    // Yarım kalan işin yeri listede görünsün.
    void courses.reload();
  };

  if (open.at === "lesson") {
    return (
      <LessonScreen
        key={open.id}
        id={open.id}
        settings={settings}
        active={active}
        onDone={courses.reload}
        onLeave={leave}
        next={after(path, open.id, t, start)}
      />
    );
  }
  if (open.at === "exam") {
    return (
      <Exam
        key={open.id}
        id={open.id}
        title={open.title}
        active={active}
        onGraded={() => void courses.reload()}
        onLeave={leave}
      />
    );
  }

  const current = picked ?? next?.module ?? path.modules[0]?.id;
  const module = path.modules.find((one) => one.id === current);
  const line = (id: string, number: number | null, title: string, note: string, tag: React.ReactNode) => (
    <li key={id}>
      <button
        className="case-line module-line"
        aria-current={current === id ? "true" : undefined}
        onClick={() => {
          setPicked(id);
          window.scrollTo(0, 0);
        }}
      >
        <span className="muted">{number}</span>
        <strong>{title}</strong>
        <span className="muted">{note}</span>
        {tag}
      </button>
    </li>
  );
  return (
    <>
      <header className="screen-head">
        <div>
          <h1>{t.courses.title}</h1>
          <p className="muted">{t.courses.hint}</p>
          {t.courses.language && <p>{t.courses.language}</p>}
        </div>
      </header>
      <div className="course-top">
        <div className="toggle" role="group" aria-label={t.courses.paths}>
          {paths.map((one) => (
            <button
              key={one.id}
              aria-pressed={one.id === path.id}
              onClick={() => {
                setChosen(one.id);
                setPicked(undefined);
              }}
            >
              {one.title}
            </button>
          ))}
        </div>
        <p className="course-goal">{inline(path.goal)}</p>
        {next ? (
          <button className="primary" onClick={() => start(next)}>
            {next.started
              ? t.courses.resume(next.title)
              : next.at === "lesson"
              ? t.courses.next(next.title)
              : next.module === FINAL
                ? t.courses.nextFinal
                : t.courses.nextExam(next.title)}
          </button>
        ) : (
          <p>{t.courses.finished}</p>
        )}
      </div>
      <div className={picked ? "split picked" : "split"}>
        <nav className="split-list" aria-label={t.courses.modules}>
          <ol className="case-lines">
            {path.modules.map((one, index) => {
              const done = one.lessons.filter((lesson) => lesson.done).length;
              return line(
                one.id,
                index + 1,
                one.title,
                done > 0 ? t.courses.lessonsDone(done, one.lessons.length) : t.courses.notStarted(one.lessons.length),
                one.state !== "unmeasured" && <StateTag state={one.state} />,
              );
            })}
            {line(
              FINAL,
              null,
              t.courses.final,
              path.title,
              path.exam.last && <StateTag state={path.exam.passed ? "ready" : "weak"} />,
            )}
          </ol>
        </nav>
        <div className="split-detail" key={`${path.id}/${current}`}>
          <button className="quiet split-back" onClick={() => setPicked(undefined)}>
            {t.courses.back}
          </button>
          {module ? (
            <ModuleDetail
              module={module}
              onLesson={(id) => {
                setPicked(module.id);
                setOpen({ at: "lesson", id });
              }}
              onExam={() => start({ at: "exam", id: module.exam.id, title: module.title, module: module.id })}
              onChange={courses.reload}
            />
          ) : (
            <>
              <section>
                <h2>{t.courses.final}</h2>
                <p>{t.courses.finalHint}</p>
                <ExamIntro
                  exam={path.exam}
                  onExam={() => start({ at: "exam", id: path.exam.id, title: t.courses.final, module: FINAL })}
                />
              </section>
              <MoreQuestions key={path.id} title={path.title} goal={path.goal} />
            </>
          )}
        </div>
      </div>
    </>
  );
}

function nextOf(path: CoursePath, final: string): Step | undefined {
  for (const module of path.modules) {
    const lesson = module.lessons.find((one) => !one.done);
    const exam = module.exam;
    // Sınavı geçilen modülün dersleri zorunlu değildir; bileni geri tutmaz.
    if (module.exam.passed) continue;
    if (lesson) return { at: "lesson", id: lesson.id, title: lesson.title, module: module.id, started: lesson.started };
    return { at: "exam", id: exam.id, title: module.title, module: module.id, started: exam.started };
  }
  return path.exam.passed ? undefined : { at: "exam", id: path.exam.id, title: final, module: FINAL, started: path.exam.started };
}

/** Bu dersten sonra: modülün sonraki dersi, son dersse modülün sınavı. */
function after(path: CoursePath, lesson: string, t: ReturnType<typeof useTexts>, start: (step: Step) => void) {
  const module = path.modules.find((one) => one.lessons.some((row) => row.id === lesson));
  if (!module) return undefined;
  const next = module.lessons[module.lessons.findIndex((row) => row.id === lesson) + 1];
  return next
    ? {
        label: t.courses.lessonNext(next.title),
        go: () => start({ at: "lesson", id: next.id, title: next.title, module: module.id }),
      }
    : {
        label: t.courses.toExam,
        go: () => start({ at: "exam", id: module.exam.id, title: module.title, module: module.id }),
      };
}

type LessonScreenProps = {
  id: string;
  settings: Settings;
  active: boolean;
  onDone: () => Promise<void>;
  onLeave: () => void;
  next: { label: string; go: () => void } | undefined;
};

function LessonScreen({ id, onDone, ...rest }: LessonScreenProps) {
  const t = useTexts();
  const lesson = useLoad(async () => {
    const [view, saved] = await Promise.all([api.lesson(id), api.coursePlace(`lesson:${id}`)]);
    return { view, saved };
  }, id);
  if (!lesson.data) {
    return lesson.failure ? (
      <ErrorNote failure={lesson.failure} onRetry={() => void lesson.reload()} />
    ) : (
      <Busy>{t.common.loading}</Busy>
    );
  }
  return (
    <LessonPlayer
      {...rest}
      lesson={lesson.data.view}
      saved={lesson.data.saved}
      onFinish={async () => {
        await api.finishLesson(id);
        void onDone();
      }}
    />
  );
}
