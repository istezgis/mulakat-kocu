/** Eğitimler: dersler, meslekler, sertifikalar. Ders ve sınav bütün ekranı kaplar. */
import { useEffect, useState } from "react";
import { api, type Settings } from "../api";
import { ErrorNote } from "../ErrorNote";
import { Certificates } from "../courses/Certificates";
import { Exam } from "../courses/Exam";
import { isDone, type Item, ofAll, ofPath } from "../courses/items";
import { LessonPlayer } from "../courses/LessonPlayer";
import { ExamIntro, ModuleDetail, MoreQuestions } from "../courses/ModuleDetail";
import { ProjectDetail } from "../courses/ProjectDetail";
import { Roles } from "../courses/Roles";
import { useTexts } from "../i18n";
import { useLoad } from "../load";
import { inline } from "../Prose";
import { Busy, StateTag } from "../ui";

type Open = { at: "list" } | { at: "lesson"; id: string } | { at: "exam"; id: string; title: string };
/** Sıradaki ilk bitmemiş iş. `item`: listedeki satırı. */
type Step = { at: "lesson" | "exam" | "project"; id: string; title: string; item: string };
type View = "lessons" | "roles" | "certificates";
type Props = { settings: Settings; active: boolean; onSave: (settings: Settings) => Promise<void> };
/** Dört eğitim birlikte, seviye seviye. */
const ALL = "all";

export function Courses({ settings, active, onSave }: Props) {
  const t = useTexts();
  const courses = useLoad(async () => {
    const [paths, career] = await Promise.all([api.courses(), api.career()]);
    return { paths, career };
  });
  const [view, setView] = useState<View>("lessons");
  const [chosen, setChosen] = useState(ALL);
  const [picked, setPicked] = useState<string>();
  const [open, setOpen] = useState<Open>({ at: "list" });

  // Yeni motorlarda `scrollTo` söz döndürür; etkiden dışarı verilmez.
  useEffect(() => {
    window.scrollTo(0, 0);
  }, [open, view]);

  if (!courses.data) {
    return courses.failure ? (
      <ErrorNote failure={courses.failure} onRetry={() => void courses.reload()} />
    ) : (
      <Busy>{t.common.loading}</Busy>
    );
  }
  const { paths, career } = courses.data;
  const path = paths.find((one) => one.id === chosen);
  const groups = path ? ofPath(path, career) : ofAll(paths, career);
  const items = groups.flatMap((group) => group.items);
  const next = nextOf(items, t);
  const start = (step: Step) => {
    setPicked(step.item);
    if (step.at === "lesson") setOpen({ at: "lesson", id: step.id });
    if (step.at === "exam") setOpen({ at: "exam", id: step.id, title: step.title });
  };
  const leave = () => {
    setOpen({ at: "list" });
    // Yarım kalan işin yeri listede görünsün.
    void courses.reload();
  };
  const show = (path: string, item?: string) => {
    setChosen(path);
    setPicked(item);
    setView("lessons");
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
        next={after(items, open.id, t, start)}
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

  const current = items.find((item) => item.id === (picked ?? next?.item)) ?? items[0];
  const views = [
    ["lessons", t.courses.viewLessons],
    ["roles", t.courses.viewRoles],
    ["certificates", t.courses.viewCertificates],
  ] as const;
  const head = (
    <header className="screen-head">
      <div>
        <h1>{t.courses.title}</h1>
        {view === "lessons" && <p className="muted">{t.courses.hint}</p>}
        {t.courses.language && <p>{t.courses.language}</p>}
      </div>
      <div className="toggle" role="group" aria-label={t.courses.views}>
        {views.map(([id, label]) => (
          <button key={id} aria-pressed={view === id} onClick={() => setView(id)}>
            {label}
          </button>
        ))}
      </div>
    </header>
  );
  if (view === "roles") {
    return (
      <>
        {head}
        <Roles career={career} paths={paths} onModule={(id) => show(ALL, id)} onPath={(id) => show(id)} />
      </>
    );
  }
  if (view === "certificates") {
    return (
      <>
        {head}
        <Certificates career={career} paths={paths} settings={settings} onSave={onSave} onPick={show} />
      </>
    );
  }

  let number = 0;
  return (
    <>
      {head}
      <div className="course-top">
        <div className="toggle" role="group" aria-label={t.courses.paths}>
          {[{ id: ALL, title: t.courses.all }, ...paths].map((one) => (
            <button
              key={one.id}
              aria-pressed={one.id === chosen}
              onClick={() => {
                setChosen(one.id);
                setPicked(undefined);
              }}
            >
              {one.title}
            </button>
          ))}
        </div>
        <p className="course-goal">{path ? inline(path.goal) : t.courses.allGoal}</p>
        {next ? (
          <button className="primary" onClick={() => start(next)}>
            {next.label}
          </button>
        ) : (
          <p>{t.courses.finished}</p>
        )}
      </div>
      <div className={picked ? "split picked" : "split"}>
        <nav className="split-list" aria-label={t.courses.modules}>
          {groups.map((group, place) => (
            <div className="course-stage" key={group.id}>
              {group.title && (
                <>
                  <h2>{t.courses.level(place + 1, group.title)}</h2>
                  <p className="muted">{group.goal}</p>
                </>
              )}
              <ol className="case-lines">
                {group.items.map((item) => (
                  <Line
                    key={item.id}
                    item={item}
                    number={item.kind === "module" ? ++number : null}
                    current={item === current}
                    onPick={() => {
                      setPicked(item.id);
                      window.scrollTo(0, 0);
                    }}
                  />
                ))}
              </ol>
            </div>
          ))}
        </nav>
        <div className="split-detail" key={`${chosen}/${current?.id}`}>
          <button className="quiet split-back" onClick={() => setPicked(undefined)}>
            {t.courses.back}
          </button>
          {current?.kind === "module" && (
            <ModuleDetail
              module={current.module}
              onLesson={(id) => {
                setPicked(current.id);
                setOpen({ at: "lesson", id });
              }}
              onExam={() => {
                setPicked(current.id);
                setOpen({ at: "exam", id: current.module.exam.id, title: current.module.title });
              }}
              onChange={courses.reload}
            />
          )}
          {current?.kind === "final" && (
            <>
              <section>
                <h2>{path ? t.courses.final : `${current.path.title}: ${t.courses.final}`}</h2>
                <p>{t.courses.finalHint}</p>
                <ExamIntro
                  exam={current.path.exam}
                  onExam={() => {
                    setPicked(current.id);
                    setOpen({ at: "exam", id: current.path.exam.id, title: t.courses.final });
                  }}
                />
              </section>
              <MoreQuestions key={current.path.id} title={current.path.title} goal={current.path.goal} />
            </>
          )}
          {current?.kind === "project" && (
            <ProjectDetail
              project={current.project}
              done={current.done}
              path={paths.find((one) => one.id === current.project.path)?.title}
              onChange={courses.reload}
            />
          )}
        </div>
      </div>
    </>
  );
}

type LineProps = { item: Item; number: number | null; current: boolean; onPick: () => void };

function Line({ item, number, current, onPick }: LineProps) {
  const t = useTexts();
  const row = () => {
    if (item.kind === "module") {
      const all = item.module.lessons.length;
      const done = item.module.lessons.filter((lesson) => lesson.done).length;
      return {
        title: item.module.title,
        note: done > 0 ? t.courses.lessonsDone(done, all) : t.courses.notStarted(all),
        state: item.module.state,
      };
    }
    if (item.kind === "project") {
      return { title: item.project.title, note: t.courses.project, state: item.done ? "ready" : "unmeasured" } as const;
    }
    const { exam, title } = item.path;
    return {
      title: t.courses.final,
      note: title,
      state: exam.passed ? "ready" : exam.last ? "weak" : "unmeasured",
    } as const;
  };
  const { title, note, state } = row();
  return (
    <li>
      <button className="case-line module-line" aria-current={current ? "true" : undefined} onClick={onPick}>
        <span className="muted">{number}</span>
        <strong>{title}</strong>
        <span className="muted">{note}</span>
        {state !== "unmeasured" && <StateTag state={state} />}
      </button>
    </li>
  );
}

function nextOf(items: Item[], t: ReturnType<typeof useTexts>): (Step & { label: string }) | undefined {
  // Sınavı geçilen modülün dersleri zorunlu değildir; bileni geri tutmaz.
  const item = items.find((one) => !isDone(one));
  if (!item) return undefined;
  if (item.kind === "project") {
    const { id, title } = item.project;
    return { at: "project", id, title, item: item.id, label: t.courses.nextProject(title) };
  }
  if (item.kind === "final") {
    const { exam, title } = item.path;
    const label = exam.started ? t.courses.resume(`${title}, ${t.courses.final}`) : t.courses.nextFinal;
    return { at: "exam", id: exam.id, title: t.courses.final, item: item.id, label };
  }
  const { lessons, exam, title } = item.module;
  const lesson = lessons.find((one) => !one.done);
  if (lesson) {
    const label = lesson.started ? t.courses.resume(lesson.title) : t.courses.next(lesson.title);
    return { at: "lesson", id: lesson.id, title: lesson.title, item: item.id, label };
  }
  const label = exam.started ? t.courses.resume(title) : t.courses.nextExam(title);
  return { at: "exam", id: exam.id, title, item: item.id, label };
}

/** Bu dersten sonra: modülün sonraki dersi, son dersse modülün sınavı. */
function after(items: Item[], lesson: string, t: ReturnType<typeof useTexts>, start: (step: Step) => void) {
  const module = items
    .flatMap((item) => (item.kind === "module" ? item.module : []))
    .find((one) => one.lessons.some((row) => row.id === lesson));
  if (!module) return undefined;
  const next = module.lessons[module.lessons.findIndex((row) => row.id === lesson) + 1];
  return next
    ? {
        label: t.courses.lessonNext(next.title),
        go: () => start({ at: "lesson", id: next.id, title: next.title, item: module.id }),
      }
    : {
        label: t.courses.toExam,
        go: () => start({ at: "exam", id: module.exam.id, title: module.title, item: module.id }),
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
