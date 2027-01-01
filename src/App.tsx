/** Ana iskelet: hangi ekran açık, hangi veri yüklü, masada hangi tur duruyor. */
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, type LevelChoice, type NewExercise, type Provider, type Scope, type Settings, toFailure, type Writing } from "./api";
import { ErrorNote } from "./ErrorNote";
import { Boundary } from "./Boundary";
import { ExerciseProvider } from "./exercise/ExerciseContext";
import { ExerciseNotice } from "./exercise/ExerciseNotice";
import { systemTexts, TextsProvider, texts } from "./i18n";
import { useLoad } from "./load";
import { AccountDialog, ConnectDialog } from "./mentor/ConnectDialog";
import { MentorProvider, useMentor } from "./mentor/MentorContext";
import { Cases } from "./screens/Cases";
import { Courses } from "./screens/Courses";
import { type JobChoice, Jobs } from "./screens/Jobs";
import { Rehearsals } from "./screens/Rehearsals";
import { Score } from "./screens/Score";
import { SettingsScreen } from "./screens/Settings";
import { Setup } from "./screens/Setup";
import { Today } from "./screens/Today";
import { Topics } from "./screens/Topics";
import { TopBar, type Tab } from "./TopBar";
import { useRound } from "./today/useRound";
import { Busy } from "./ui";

export function App() {
  const settings = useLoad(api.settings);
  const [saved, setSaved] = useState<Settings>();
  const now = saved ?? settings.data;
  const latest = useRef(now);
  latest.current = now;

  // Tema ve dil, <html> etiketinin özelliklerine yazılır; renkleri styles/tokens.css seçer.
  useEffect(() => {
    if (!now) return;
    document.documentElement.dataset.theme = now.theme;
    document.documentElement.lang = now.lang;
    // Pencere çubuğu da aynı temaya geçsin. null: sistemi izle.
    void getCurrentWindow().setTheme(now.theme === "system" ? null : now.theme);
  }, [now]);

  useEffect(() => {
    // Bırakma alanı dışına düşen dosya, pencerenin o dosyayı açıp uygulamayı kapatmasına yol açmasın.
    const block = (event: DragEvent) => event.preventDefault();
    window.addEventListener("dragover", block);
    window.addEventListener("drop", block);
    return () => {
      window.removeEventListener("dragover", block);
      window.removeEventListener("drop", block);
    };
  }, []);

  const save = useCallback(async (next: Settings) => {
    await api.saveSettings(next);
    latest.current = next;
    setSaved(next);
  }, []);

  const connected = useCallback(
    async (provider: Provider, chosen: boolean) => {
      const old = latest.current;
      if (!old) return;
      // "Hangisi bağlıysa" seçiliyse dokunma; kapalı ya da ötekisi seçiliyse kullanıcının bağladığına geç.
      const mentor = old.mentor === "auto" && !chosen ? "auto" : provider;
      if (mentor !== old.mentor || !old.setup_done) await save({ ...old, mentor, setup_done: true });
    },
    [save],
  );

  if (!now) {
    return (
      // Dil ayarı henüz okunamadı; bilgisayarın dili kullanılır.
      <TextsProvider value={systemTexts()}>
        <div className="splash">
          {settings.failure ? (
            <ErrorNote failure={settings.failure} onRetry={() => void settings.reload()} />
          ) : (
            <Busy>{systemTexts().common.loading}</Busy>
          )}
        </div>
      </TextsProvider>
    );
  }
  return (
    <TextsProvider value={texts[now.lang]}>
      <MentorProvider choice={now.mentor} onConnected={connected}>
        <Boundary>
          <Main settings={now} onSave={save} />
        </Boundary>
      </MentorProvider>
    </TextsProvider>
  );
}

function Main({ settings, onSave }: { settings: Settings; onSave: (settings: Settings) => Promise<void> }) {
  const mentor = useMentor();
  if (!settings.setup_done && !mentor.connected) {
    return <Setup onSkip={() => onSave({ ...settings, setup_done: true })} />;
  }
  return <Workspace settings={settings} onSave={onSave} />;
}

/** Bir kez açılınca gizli kalıp durumunu koruyan ekranlar: yarım tur, okunan ilanlar, yazılan vaka cevabı, süren prova, yarım ders. */
const KEPT: readonly Tab[] = ["today", "courses", "jobs", "cases", "rehearsal"];

function Workspace({ settings, onSave }: { settings: Settings; onSave: (settings: Settings) => Promise<void> }) {
  const [tab, setTab] = useState<Tab>("today");
  const [visited, setVisited] = useState<readonly Tab[]>(["today"]);
  const [writing, setWriting] = useState<Writing>();
  const [job, setJob] = useState<JobChoice>(null);
  const [caseJob, setCaseJob] = useState<number | null>(null);
  const [rehearsalJob, setRehearsalJob] = useState<number | null>(null);
  const overview = useLoad(api.overview);
  const readiness = useLoad(api.readiness);
  const round = useRound();
  const latestTab = useRef(tab);
  latestTab.current = tab;

  const reloadOverview = overview.reload;
  const reloadReadiness = readiness.reload;
  const refresh = useCallback(async () => {
    await Promise.all([reloadOverview(), reloadReadiness()]);
  }, [reloadOverview, reloadReadiness]);

  useEffect(() => {
    const stop = api.onWriting((event) => {
      setWriting(event);
      if (event.state === "done") void refresh();
    });
    return () => void stop.then((unlisten) => unlisten());
  }, [refresh]);

  // Sorular, konu adları ve vakalar da çevrilir: dil değişince masa ve gizli ekranlar yenilenir.
  const lang = useRef(settings.lang);
  const startRound = round.start;
  useEffect(() => {
    if (lang.current === settings.lang) return;
    lang.current = settings.lang;
    setVisited(["today", latestTab.current]);
    void startRound({ mode: "daily" });
    void refresh();
  }, [settings.lang, startRound, refresh]);

  // "Yeniden dene" aynı konuları istesin diye son istek tutulur.
  const wanted = useRef<string[]>([]);
  const write = (topics = wanted.current) => {
    wanted.current = topics;
    api.writeQuestions(topics).catch((error) => setWriting({ state: "failed", ...toFailure(error) }));
  };

  const go = (next: Tab) => {
    setTab(next);
    setVisited((now) => (now.includes(next) ? now : [...now, next]));
    window.scrollTo(0, 0);
  };
  const start = (scope: Scope, name?: string) => {
    void round.start(scope, name);
    go("today");
  };
  const setLevel = async (level: LevelChoice, topic?: string) => {
    if (topic) await api.setTopicLevel(topic, level);
    else await onSave({ ...settings, level });
    void refresh();
  };
  const openExercise = (made: Pick<NewExercise, "id" | "title">) => start({ mode: "exercise", id: made.id }, made.title);
  const exerciseReady = (made: NewExercise) => {
    void refresh();
    if (latestTab.current !== "today" || round.touched.current) return false;
    openExercise(made);
    return true;
  };

  if (!overview.data) {
    return (
      <div className="splash">
        {overview.failure ? (
          <ErrorNote failure={overview.failure} onRetry={() => void overview.reload()} />
        ) : (
          <Busy>{texts[settings.lang].common.loading}</Busy>
        )}
      </div>
    );
  }
  const data = { overview: overview.data, readiness };

  const screen = (name: Tab) => {
    switch (name) {
      case "today":
        return (
          <Today
            overview={data.overview}
            round={round}
            writing={writing}
            onWrite={write}
            active={tab === "today"}
            level={settings.level}
            onLevel={setLevel}
            onStart={start}
            onRefresh={() => void refresh()}
            onTopics={() => go("topics")}
          />
        );
      case "courses":
        return <Courses settings={settings} active={tab === "courses"} onSave={onSave} />;
      case "topics":
        return <Topics overview={data.overview} onStart={start} onChange={refresh} />;
      case "jobs":
        return (
          <Jobs
            {...data}
            selected={job}
            onSelect={setJob}
            onStart={start}
            onChange={refresh}
            onSolveCase={(id) => {
              setCaseJob(id);
              go("cases");
            }}
            onRehearse={(id) => {
              setRehearsalJob(id);
              go("rehearsal");
            }}
          />
        );
      case "cases":
        return <Cases jobs={data.overview.jobs} job={caseJob} level={settings.level} onJob={setCaseJob} onChange={refresh} />;
      case "rehearsal":
        return (
          <Rehearsals
            jobs={data.overview.jobs}
            topics={data.overview.topics}
            job={rehearsalJob}
            lang={settings.lang}
            active={tab === "rehearsal"}
            onJob={setRehearsalJob}
            onAddJob={() => {
              setJob("new");
              go("jobs");
            }}
            onStart={start}
            onChange={refresh}
            settings={settings}
            onSave={onSave}
            onProfile={() => go("settings")}
          />
        );
      case "score":
        return (
          <Score
            readiness={readiness}
            traps={data.overview.traps}
            onStart={start}
            onToday={() => go("today")}
            onOpenJob={(id) => {
              setJob(id);
              go("jobs");
            }}
          />
        );
      case "settings":
        return <SettingsScreen settings={settings} writing={writing} onWrite={write} onSave={onSave} />;
    }
  };
  const kept = KEPT.filter((name) => visited.includes(name));

  return (
    <ExerciseProvider level={settings.level} onReady={exerciseReady} onOpen={openExercise}>
      <div className="shell">
        <TopBar tab={tab} onGo={go} />
        <main className="content">
          {tab !== "today" && tab !== "topics" && <ExerciseNotice />}
          {overview.failure && <ErrorNote failure={overview.failure} onRetry={() => void overview.reload()} />}
          {kept.map((name) => (
            <div key={name} className={name === "today" ? "screen wide" : "screen"} hidden={tab !== name}>
              <Boundary>{screen(name)}</Boundary>
            </div>
          ))}
          {!KEPT.includes(tab) && (
            <div key={tab} className="screen">
              <Boundary>{screen(tab)}</Boundary>
            </div>
          )}
        </main>
      </div>
      <ConnectDialog />
      <AccountDialog />
    </ExerciseProvider>
  );
}
