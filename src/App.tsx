import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useState } from "react";
import { APP_NAME } from "./app-name";
import {
  api,
  type Failure,
  type Overview,
  type Question,
  type Scope,
  type Settings,
  toFailure,
  type Writing,
} from "./api";
import { ErrorNote } from "./ui";
import { TextsProvider, texts } from "./i18n";
import { Quiz } from "./quiz/Quiz";
import { Jobs } from "./screens/Jobs";
import { SettingsScreen } from "./screens/Settings";
import { Today } from "./screens/Today";
import { Topics } from "./screens/Topics";

const TABS = ["today", "topics", "jobs", "settings"] as const;
type Tab = (typeof TABS)[number];

/** Devam eden tur. `key` her turda değişir; React böylece eski turun durumunu taşımaz. */
type Round = { key: number; scope: Scope; questions: Question[] };

export function App() {
  const [tab, setTab] = useState<Tab>("today");
  const [settings, setSettings] = useState<Settings>();
  const [overview, setOverview] = useState<Overview>();
  const [round, setRound] = useState<Round>();
  const [writing, setWriting] = useState<Writing>();
  const [failure, setFailure] = useState<Failure>();

  // Hata yakalamayı tek yerde topla: iş başarısızsa ekranda göster.
  const attempt = useCallback(async (work: () => Promise<void>) => {
    try {
      setFailure(undefined);
      await work();
    } catch (error) {
      setFailure(toFailure(error));
    }
  }, []);

  const refresh = useCallback(() => attempt(async () => setOverview(await api.overview())), [attempt]);

  useEffect(() => {
    void attempt(async () => setSettings(await api.settings()));
    void refresh();
    const stop = api.onWriting((event) => {
      setWriting(event);
      if (event.state === "done") void refresh();
    });
    return () => void stop.then((unlisten) => unlisten());
  }, [attempt, refresh]);

  // Tema ve dil, <html> etiketinin özelliklerine yazılır; renkleri styles.css seçer.
  useEffect(() => {
    if (!settings) return;
    document.documentElement.dataset.theme = settings.theme;
    document.documentElement.lang = settings.lang;
    // Pencere çubuğu da aynı temaya geçsin. null: sistemi izle.
    void getCurrentWindow().setTheme(settings.theme === "system" ? null : settings.theme);
  }, [settings]);

  if (!settings || !overview) {
    return failure ? <ErrorNote failure={failure} /> : null;
  }

  const t = texts[settings.lang];

  const start = (scope: Scope) =>
    attempt(async () => setRound({ key: Date.now(), scope, questions: await api.startSession(scope) }));

  const save = (next: Settings) =>
    attempt(async () => {
      await api.saveSettings(next);
      setSettings(next);
      await refresh();
    });

  if (round) {
    return (
      <TextsProvider value={t}>
        <Quiz
          key={round.key}
          questions={round.questions}
          mentorOn={settings.mentor !== "off"}
          onAgain={() => void start(round.scope)}
          onLeave={() => {
            setRound(undefined);
            void refresh();
          }}
        />
      </TextsProvider>
    );
  }

  return (
    <TextsProvider value={t}>
      <div className="shell">
        <nav className="nav" aria-label={APP_NAME}>
          <p className="brand">{APP_NAME}</p>
          {TABS.map((name) => (
            <button
              key={name}
              className="tab"
              aria-current={tab === name ? "page" : undefined}
              onClick={() => setTab(name)}
            >
              {t.nav[name]}
            </button>
          ))}
        </nav>
        <main className="page">
          {failure && <ErrorNote failure={failure} />}
          {tab === "today" && <Today overview={overview} writing={writing} onStart={start} onAddJobs={() => setTab("jobs")} />}
          {tab === "topics" && <Topics topics={overview.topics} onStart={start} />}
          {tab === "jobs" && <Jobs jobs={overview.jobs} topics={overview.topics} onStart={start} onChange={refresh} />}
          {tab === "settings" && <SettingsScreen settings={settings} writing={writing} onSave={save} />}
        </main>
      </div>
    </TextsProvider>
  );
}
