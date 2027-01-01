/**
 * Ders ekranı. Sıra hep aynı: eski bir soruyu hatırla, slaytlar, dersin sorusu.
 * Üstte şema, altında anlatım; okunan cümle koyu yazılır, şemada anlattığı yer işaretlenir.
 */
import { useEffect, useRef, useState } from "react";
import { api, type CourseQuestion, type Failure, type Lesson, type Settings, toFailure, type Verdict } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { inline } from "../Prose";
import { Ask, Why } from "./Ask";
import { useNarration } from "./useNarration";
import { Visual } from "./Visual";

type Props = {
  lesson: Lesson;
  /** Yarıda bırakılan yer. */
  saved: string | null;
  settings: Settings;
  /** Ekran açık mı? Gizliyken okumaz, tuş dinlemez. */
  active: boolean;
  /** Dersin sorusu yanıtlandı; ders bitti sayılır. */
  onFinish: () => Promise<void>;
  onLeave: () => void;
  /** Dersten sonra gidilecek yer. */
  next: { label: string; go: () => void } | undefined;
};

type Place = { at: "recall" } | { at: "slide"; slide: number; step: number } | { at: "check" };
const FIRST: Place = { at: "slide", slide: 0, step: 0 };

export function LessonPlayer({ lesson, saved, settings, active, onFinish, onLeave, next }: Props) {
  const t = useTexts();
  const [place, setPlace] = useState<Place>(() => readPlace(saved, lesson) ?? (lesson.recall ? { at: "recall" } : FIRST));
  const [playing, setPlaying] = useState(false);
  const { slides } = lesson;
  const slide = place.at === "slide" ? slides[place.slide] : undefined;
  const say = place.at === "slide" ? slide?.say[place.step] : undefined;

  const forward = () => {
    if (place.at !== "slide" || !slide) return;
    if (place.step + 1 < slide.say.length) setPlace({ ...place, step: place.step + 1 });
    else if (place.slide + 1 < slides.length) setPlace({ at: "slide", slide: place.slide + 1, step: 0 });
    else {
      setPlaying(false);
      setPlace({ at: "check" });
    }
  };
  const back = () => {
    if (place.at === "check") setPlace(endOf(slides.length - 1));
    if (place.at !== "slide") return;
    if (place.step > 0) setPlace({ ...place, step: place.step - 1 });
    else if (place.slide > 0) setPlace(endOf(place.slide - 1));
  };
  const endOf = (index: number): Place => ({ at: "slide", slide: index, step: slides[index]!.say.length - 1 });

  useEffect(() => {
    if (place.at === "recall") return;
    // Yer yazılamazsa ders yine sürer, yalnızca ara verilince baştan başlar.
    api.saveCoursePlace(`lesson:${lesson.id}`, JSON.stringify(place)).catch(() => {});
  }, [lesson.id, place]);

  // Başka ekrana geçilince ses kesilir ve dönünce kendiliğinden başlamaz.
  useEffect(() => {
    if (!active) setPlaying(false);
  }, [active]);
  const key = place.at === "slide" ? `${place.slide}/${place.step}` : place.at;
  const silent = useNarration(say?.t, key, playing && active, settings, (ok) => (ok ? forward() : setPlaying(false)));

  const keys = useRef<(event: KeyboardEvent) => void>(undefined);
  keys.current = (event) => {
    if (event.metaKey || event.ctrlKey || event.altKey || document.querySelector("dialog[open]")) return;
    const target = event.target instanceof Element ? event.target : document.body;
    if (target.closest("input, textarea, select, pre")) return;
    if (event.key === "ArrowRight") forward();
    else if (event.key === "ArrowLeft") back();
    // Odak bir düğmedeyse boşluk o düğmenindir.
    else if (event.key === " " && !event.repeat && !target.closest("button, a, summary")) setPlaying(!playing);
    else return;
    event.preventDefault();
  };
  const onSlides = place.at === "slide";
  useEffect(() => {
    if (!active || !onSlides) return;
    const listen = (event: KeyboardEvent) => keys.current?.(event);
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, [active, onSlides]);

  const head = (
    <div className="lesson-head">
      <p className="muted">
        {lesson.module}, {lesson.title}
      </p>
      <button className="quiet" onClick={onLeave}>
        {t.courses.leave}
      </button>
    </div>
  );

  if (place.at === "recall" && lesson.recall) {
    return (
      <div className="lesson column">
        {head}
        <One
          key="recall"
          title={t.courses.recall}
          hint={t.courses.recallHint(lesson.recall.module)}
          question={lesson.recall}
          active={active}
          next={{ label: t.courses.toSlides, go: () => setPlace(FIRST) }}
        />
      </div>
    );
  }
  if (place.at !== "slide" || !slide) {
    return (
      <div className="lesson column">
        {head}
        <One
          key="check"
          title={t.courses.check}
          question={lesson.check}
          active={active}
          onAnswered={onFinish}
          onBack={back}
          next={next}
          onLeave={onLeave}
        />
      </div>
    );
  }
  return (
    <div className="lesson">
      {head}
      <h1>{inline(slide.title)}</h1>
      <div className="stage">
        <Visual shape={slide.visual} on={say?.on ?? null} />
      </div>
      {/* Ekranda yalnızca o anki cümle durur: göz şemada kalsın, okunacak yazı az olsun. */}
      <p className="narration" aria-live={playing ? "off" : "polite"}>
        {say && inline(say.t)}
      </p>
      {silent && <p className="notice">{t.courses.silent}</p>}
      <div className="lesson-bar">
        <button className="secondary" disabled={place.slide === 0 && place.step === 0} onClick={back}>
          {t.courses.previous}
        </button>
        <button className="secondary" aria-pressed={playing} onClick={() => setPlaying(!playing)}>
          {playing ? t.courses.pause : t.courses.listen}
        </button>
        <button className="secondary" onClick={forward}>
          {t.courses.forward}
        </button>
        <p>{t.courses.slide(place.slide + 1, slides.length, place.step + 1, slide.say.length)}</p>
        <p className="muted">{t.courses.keys}</p>
      </div>
    </div>
  );
}

function readPlace(saved: string | null, lesson: Lesson): Place | undefined {
  try {
    const place = saved && (JSON.parse(saved) as Place);
    if (!place) return undefined;
    if (place.at === "check") return place;
    // İçerik değişmişse yer artık olmayabilir.
    return place.at === "slide" && lesson.slides[place.slide]?.say[place.step] ? place : undefined;
  } catch {
    return undefined;
  }
}

type OneProps = {
  title: string;
  hint?: string;
  question: CourseQuestion;
  active: boolean;
  onAnswered?: () => Promise<void>;
  onBack?: () => void;
  next: { label: string; go: () => void } | undefined;
  onLeave?: () => void;
};

/** Tek soru: seç, cevapla, gerekçesini oku, sürdür. */
function One({ title, hint, question, active, onAnswered, onBack, next, onLeave }: OneProps) {
  const t = useTexts();
  const [picked, setPicked] = useState<string>();
  const [verdict, setVerdict] = useState<Verdict>();
  const [failure, setFailure] = useState<Failure>();
  const busy = useRef(false);
  const go = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (verdict) go.current?.focus({ preventScroll: true });
  }, [verdict]);

  const answer = async () => {
    if (!picked || busy.current) return;
    busy.current = true;
    setFailure(undefined);
    try {
      const got = await api.answerCourse(question.id, picked);
      await onAnswered?.();
      setVerdict(got);
    } catch (error) {
      setFailure(toFailure(error));
    } finally {
      busy.current = false;
    }
  };
  return (
    <div className="quiz-body">
      <div className="question-head">
        <h1>{title}</h1>
        {hint && <p className="muted">{hint}</p>}
      </div>
      <Ask
        question={question}
        picked={picked}
        onPick={setPicked}
        verdict={verdict}
        active={active}
        onEnter={() => void answer()}
      />
      {failure && <ErrorNote failure={failure} onRetry={() => void answer()} />}
      {verdict && <Why verdict={verdict} />}
      <div className="row">
        {!verdict ? (
          <>
            <button className="primary" disabled={!picked} onClick={() => void answer()}>
              {t.courses.answer}
            </button>
            {onBack && (
              <button className="secondary" onClick={onBack}>
                {t.courses.previous}
              </button>
            )}
          </>
        ) : (
          <>
            {next && (
              <button ref={go} className="primary" onClick={next.go}>
                {next.label}
              </button>
            )}
            {onLeave && (
              <button className="secondary" onClick={onLeave}>
                {t.courses.toList}
              </button>
            )}
          </>
        )}
      </div>
    </div>
  );
}
