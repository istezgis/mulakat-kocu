/**
 * Egzersiz yazımı. Dakikalar sürebilir; durum ekranların üstünde tutulur ki
 * kullanıcı başka ekrana geçince iş ve yazdığı istek kaybolmasın.
 */
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { api, type Failure, type LevelChoice, type NewExercise, toFailure } from "../api";

export type Request = { text: string; count: 5 | 10; level: LevelChoice };
export type Making =
  | { at: "idle" }
  | { at: "making"; phase: "starting" | "writing" | "checking" }
  | { at: "done"; made: NewExercise; opened: boolean }
  | { at: "failed"; failure: Failure };

type Exercise = {
  /** İstek kutusu açık mı? */
  asking: boolean;
  ask: (open: boolean) => void;
  request: Request;
  change: (part: Partial<Request>) => void;
  making: Making;
  create: () => void;
  cancel: () => void;
  dismiss: () => void;
  open: () => void;
};

const ExerciseContext = createContext<Exercise | null>(null);
export function useExercise(): Exercise {
  const value = useContext(ExerciseContext);
  if (!value) throw new Error("ExerciseProvider yok");
  return value;
}

type Props = {
  /** Genel seviye. İstekte başka bir seviye seçilene kadar kutu bunu gösterir. */
  level: LevelChoice;
  /** Masa boşsa egzersizi hemen açar ve `true` döner; yarım kalan bir turun üstüne açılmaz. */
  onReady: (made: NewExercise) => boolean;
  onOpen: (made: NewExercise) => void;
  children: React.ReactNode;
};

export function ExerciseProvider({ level, onReady, onOpen, children }: Props) {
  const [asking, ask] = useState(false);
  const [draft, setRequest] = useState<Omit<Request, "level"> & { level?: LevelChoice }>({ text: "", count: 5 });
  const request: Request = { ...draft, level: draft.level ?? level };
  const [making, setMaking] = useState<Making>({ at: "idle" });
  const busy = useRef(false);
  // Bağlanma sonrası sürdürme eski bir çizimden çağrılabilir; ref her zaman son hâli verir.
  const latest = useRef({ request, onReady });
  latest.current = { request, onReady };

  useEffect(() => {
    const stop = api.onExerciseStep((phase) =>
      setMaking((now) => (now.at === "making" ? { at: "making", phase } : now)),
    );
    return () => void stop.then((unlisten) => unlisten());
  }, []);

  const create = async () => {
    const { text, count, level } = latest.current.request;
    if (busy.current || text.trim() === "") return;
    busy.current = true;
    setMaking({ at: "making", phase: "starting" });
    try {
      const made = await api.createExercise(text.trim(), count, level);
      setMaking({ at: "done", made, opened: made.passed > 0 && latest.current.onReady(made) });
      if (made.passed > 0) {
        setRequest((now) => ({ ...now, text: "" }));
        ask(false);
      }
    } catch (error) {
      setMaking({ at: "failed", failure: toFailure(error) });
    } finally {
      busy.current = false;
    }
  };

  const value: Exercise = {
    asking,
    ask,
    request,
    change: (part) => setRequest((now) => ({ ...now, ...part })),
    making,
    create: () => void create(),
    cancel: () => void api.cancel("exercise"),
    dismiss: () => setMaking({ at: "idle" }),
    open: () => {
      if (making.at !== "done") return;
      setMaking({ ...making, opened: true });
      onOpen(making.made);
    },
  };
  return <ExerciseContext.Provider value={value}>{children}</ExerciseContext.Provider>;
}
