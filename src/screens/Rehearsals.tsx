/** Mülakat provası: seçimler ve geçmiş provalar; biri açıkken ekranda yalnızca o durur. */
import { useState } from "react";
import {
  api,
  type Failure,
  type Job,
  type Lang,
  type Rehearsal,
  type RehearsalFormat,
  type RehearsalKind,
  type RehearsalSetup,
  type Scope,
  type Settings,
  toFailure,
  type Topic,
} from "../api";
import { ErrorNote } from "../ErrorNote";
import { cost } from "../cost";
import { useTexts } from "../i18n";
import { type Loaded, useLoad } from "../load";
import { useMentor } from "../mentor/MentorContext";
import { type Film } from "../rehearsal/Films";
import { RehearsalReport } from "../rehearsal/RehearsalReport";
import { RehearsalRun } from "../rehearsal/RehearsalRun";
import { NaturalFiles } from "../rehearsal/NaturalFiles";
import { isNatural, voiceOf } from "../rehearsal/reading";
import { VoiceFiles } from "../rehearsal/VoiceFiles";
import { Busy, Choice, Confirm, Cost } from "../ui";

const MINUTES = ["10", "20", "30"] as const;

type Props = {
  jobs: Job[];
  topics: Topic[];
  /** null: listedeki ilk iş. */
  job: number | null;
  /** Arayüzün dili; provanın başlangıç dili. */
  lang: Lang;
  active: boolean;
  onJob: (job: number) => void;
  onAddJob: () => void;
  onStart: (scope: Scope, name?: string) => void;
  onChange: () => Promise<void>;
  settings: Settings;
  onSave: (settings: Settings) => Promise<void>;
  /** Özgeçmişin yazıldığı yere götürür. */
  onProfile: () => void;
};

export function Rehearsals({ jobs, topics, job, lang, active, onJob, onAddJob, onStart, onChange, settings, onSave, onProfile }: Props) {
  const past = useLoad(api.rehearsals);
  const [open, setOpen] = useState<Rehearsal>();
  /** Saklanmamış videolar. Yalnızca bellektedir: yeni prova başlayınca ya da uygulama kapanınca gider. */
  const [films, setFilms] = useState<Film[]>([]);
  const show = (run: Rehearsal | undefined) => {
    setOpen(run);
    window.scrollTo(0, 0);
  };
  const step = (run: Rehearsal) => {
    // Değerlendirme gelince uzun sayfa baştan okunur.
    if (run.report && !open?.report) window.scrollTo(0, 0);
    setOpen(run);
    if (run.report) void onChange();
  };
  const leave = () => {
    show(undefined);
    void past.reload();
  };

  const mine = { films: films.filter((film) => film.run === open?.id), onFilms: setFilms };
  if (open?.report) {
    return <RehearsalReport run={open} report={open.report} topics={topics} {...mine} onStep={step} onStart={onStart} onLeave={leave} />;
  }
  if (open) return <RehearsalRun run={open} settings={settings} active={active} {...mine} onStep={step} onLeave={leave} />;
  return (
    <div className="column stack">
      <NewRehearsal jobs={jobs} job={job} lang={lang} onJob={onJob} onAddJob={onAddJob} onStarted={(run) => {
          setFilms([]);
          show(run);
        }}
        onChange={onChange}
        settings={settings}
        onSave={onSave}
        onProfile={onProfile}
      />
      <Past
        past={past}
        onOpen={show}
        onRemoved={() => {
          void past.reload();
          void onChange();
        }}
      />
    </div>
  );
}

type NewProps = Pick<Props, "jobs" | "job" | "lang" | "onJob" | "onAddJob" | "onChange" | "settings" | "onSave" | "onProfile"> & { onStarted: (run: Rehearsal) => void };

function NewRehearsal({ jobs, job, lang, onJob, onAddJob, onStarted, onChange, settings, onSave, onProfile }: NewProps) {
  const t = useTexts();
  const mentor = useMentor();
  const [choice, setChoice] = useState<Omit<RehearsalSetup, "job">>({ lang, format: "written", kind: "mixed", minutes: 10 });
  const [planning, setPlanning] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  const voice = useLoad(api.voiceFiles);
  const natural = useLoad(api.naturalVoice);
  const spoken = choice.format !== "written";
  const deaf = spoken && !voice.data?.some((file) => file.ready);
  const target = jobs.find((one) => one.id === job) ?? jobs[0];

  const start = async (job: number) => {
    setPlanning(true);
    setFailure(undefined);
    try {
      onStarted(await api.startRehearsal({ ...choice, job }));
    } catch (error) {
      setFailure(toFailure(error));
      setPlanning(false);
    }
  };
  const blind = target?.documents.length === 0;
  const ask = () => target && mentor.withMentor(() => void start(target.id));

  return (
    <section className="rehearsal-setup">
      <h1>{t.rehearsal.title}</h1>
      <p className="prose">{t.rehearsal.intro}</p>
      {!target ? (
        <>
          <p className="muted">{t.rehearsal.noJobs}</p>
          <button className="primary" onClick={onAddJob}>
            {t.rehearsal.goJobs}
          </button>
        </>
      ) : (
        <>
          <label className="whole-line">
            {t.rehearsal.job}
            <select value={target.id} disabled={planning} onChange={(event) => onJob(Number(event.target.value))}>
              {jobs.map((one) => (
                <option key={one.id} value={one.id}>
                  {[one.company, one.role].filter(Boolean).join(", ")}
                </option>
              ))}
            </select>
          </label>
          {blind && <NoPosting key={target.id} job={target} disabled={planning} onAdded={onChange} />}
          <Choice<RehearsalKind>
            label={t.rehearsal.kind}
            value={choice.kind}
            options={t.rehearsal.kinds}
            disabled={planning}
            onChange={(kind) => setChoice({ ...choice, kind })}
          />
          <Choice<RehearsalFormat>
            label={t.rehearsal.format}
            value={choice.format}
            options={t.rehearsal.formats}
            disabled={planning}
            onChange={(format) => setChoice({ ...choice, format })}
          />
          {spoken && <p className="muted prose">{t.voice.how[choice.format as "voice" | "video"]}</p>}
          {deaf && (
            <div className="panel">
              <p>{t.voice.needed}</p>
              <VoiceFiles files={voice} />
            </div>
          )}
          {spoken && settings.read_aloud && natural.data?.ready && isNatural(voiceOf(settings, choice.lang)) && (
            <p className="muted">{t.natural.made}</p>
          )}
          {spoken && settings.read_aloud && natural.data?.supported && !natural.data.ready && (
            <details className="fold" open={natural.data.have > 0 || undefined}>
              <summary>{t.natural.offerTitle}</summary>
              <NaturalFiles voice={natural} onSave={(part) => void onSave({ ...settings, ...part }).catch(() => {})} />
            </details>
          )}
          <div className="rehearsal-pair">
            <Choice<Lang>
              label={t.rehearsal.lang}
              value={choice.lang}
              options={t.rehearsal.langs}
              disabled={planning}
              onChange={(lang) => setChoice({ ...choice, lang })}
            />
            <Choice
              label={t.rehearsal.minutes}
              value={String(choice.minutes) as (typeof MINUTES)[number]}
              options={{ "10": t.rehearsal.minutesOf(10), "20": t.rehearsal.minutesOf(20), "30": t.rehearsal.minutesOf(30) }}
              disabled={planning}
              onChange={(minutes) => setChoice({ ...choice, minutes: Number(minutes) })}
            />
          </div>
          {settings.profile === "" && !settings.profile_offered && (
            <div className="panel">
              <p>{t.rehearsal.noProfile}</p>
              <div className="row">
                <button
                  className="secondary"
                  onClick={() => {
                    void onSave({ ...settings, profile_offered: true }).catch(() => {});
                    onProfile();
                  }}
                >
                  {t.rehearsal.addProfile}
                </button>
                <button className="quiet" onClick={() => void onSave({ ...settings, profile_offered: true }).catch(() => {})}>
                  {t.rehearsal.notNow}
                </button>
              </div>
            </div>
          )}
          {planning ? (
            <Busy onCancel={() => void api.cancel("rehearsal")}>{t.rehearsal.planning}</Busy>
          ) : (
            <button className="primary" disabled={deaf} onClick={ask}>
              {mentor.statuses && !mentor.connected ? t.mentor.connectAny : blind ? t.rehearsal.startAnyway : t.rehearsal.start}
            </button>
          )}
          {failure && <ErrorNote failure={failure} onRetry={ask} />}
          {mentor.connected && !planning && <Cost tokens={cost.rehearsal(choice.minutes)} />}
          <p className="muted">
            {mentor.connected ? t.rehearsal.sent(t.mentor.names[mentor.connected]) : mentor.statuses && t.rehearsal.needsMentor}
          </p>
        </>
      )}
    </section>
  );
}

/** İlan metni olmayan iş: sorular genel kalır. Metin burada yapıştırılır ya da provaya yine de başlanır. */
function NoPosting({ job, disabled, onAdded }: { job: Job; disabled: boolean; onAdded: () => Promise<void> }) {
  const t = useTexts();
  const [text, setText] = useState("");
  const [adding, setAdding] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  const add = async () => {
    setAdding(true);
    setFailure(undefined);
    try {
      await api.attachDocument(job.id, new File([text], t.jobs.pasteName, { type: "text/plain" }));
      // Yenilenen listede işin belgesi olur ve bu kutu kalkar.
      await onAdded();
    } catch (error) {
      setFailure(toFailure(error));
      setAdding(false);
    }
  };
  return (
    <div className="panel no-posting">
      <p>
        <strong>{t.rehearsal.noPosting}</strong> {t.rehearsal.noPostingHint}
      </p>
      <textarea
        rows={4}
        aria-label={t.jobs.paste}
        placeholder={t.jobs.paste}
        value={text}
        disabled={disabled || adding}
        onChange={(event) => setText(event.target.value)}
      />
      <button className="secondary" disabled={disabled || adding || text.trim() === ""} onClick={() => void add()}>
        {t.rehearsal.addPosting}
      </button>
      {failure && <ErrorNote failure={failure} />}
    </div>
  );
}

type PastProps = { past: Loaded<Rehearsal[]>; onOpen: (run: Rehearsal) => void; onRemoved: () => void };

function Past({ past, onOpen, onRemoved }: PastProps) {
  const t = useTexts();
  const [failure, setFailure] = useState<Failure>();
  const day = new Intl.DateTimeFormat(t.locale, { dateStyle: "medium" });
  const remove = async (id: number) => {
    setFailure(undefined);
    try {
      await api.removeRehearsal(id);
      onRemoved();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };
  const stateOf = (run: Rehearsal) => {
    if (run.score !== null) return t.common.percent(run.score);
    return run.step.at === "done" ? t.rehearsal.ungraded : t.rehearsal.unfinished;
  };
  return (
    <section>
      <h2>{t.rehearsal.past}</h2>
      {failure && <ErrorNote failure={failure} />}
      {past.failure ? (
        <ErrorNote failure={past.failure} onRetry={() => void past.reload()} />
      ) : !past.data ? (
        <Busy>{t.common.loading}</Busy>
      ) : past.data.length === 0 ? (
        <p className="muted">{t.rehearsal.pastEmpty}</p>
      ) : (
        <ul className="lines">
          {past.data.map((run) => {
            const name = [run.company, run.role].filter(Boolean).join(", ");
            return (
              <li key={run.id} className="past-rehearsal">
                <div>
                  <p>
                    <strong>{name}</strong>
                  </p>
                  <p className="muted">
                    {[day.format(run.at * 1000), t.rehearsal.formats[run.setup.format], t.rehearsal.kinds[run.setup.kind], t.rehearsal.langs[run.setup.lang], stateOf(run)].join(", ")}
                  </p>
                </div>
                <button className="secondary small" aria-label={`${name}: ${run.report ? t.rehearsal.open : t.rehearsal.continue}`} onClick={() => onOpen(run)}>
                  {run.report ? t.rehearsal.open : t.rehearsal.continue}
                </button>
                <Confirm
                  label={t.common.remove}
                  name={`${name}: ${t.rehearsal.remove}`}
                  question={t.rehearsal.removeAsk}
                  action={t.rehearsal.remove}
                  onConfirm={() => void remove(run.id)}
                />
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
