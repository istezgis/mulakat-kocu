/** Turun sonu: yeni soru kaldıysa bir tur daha, kalmadıysa bunu açıkça söyler ve ne yapılabileceğini gösterir. */
import type { Overview, Scope } from "../api";
import { type Texts, useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import type { Round } from "./useRound";

/** Rust'taki SESSION_SIZE ile aynı: bundan kısa gelen tur, yeni soruların bittiğini gösterir. */
const FULL_ROUND = 7;

type Props = {
  round: Round;
  overview: Overview;
  /** Mentor şu an yazıyor. */
  writing: boolean;
  /** Tur başladıktan sonra yeni soru eklendi. */
  added: boolean;
  onWrite: (topics: string[]) => void;
  onStart: (scope: Scope, name?: string) => void;
};

export function RoundEnd({ round, overview, writing, added, onWrite, onStart }: Props) {
  const t = useTexts();
  const mentor = useMentor();
  const { scope, name } = round;
  const none = noneLeft(scope, round.questions?.length ?? 0, t);

  if (!none || added) {
    const same = scope.mode === "daily" || scope.mode === "weak" || scope.mode === "topics";
    return (
      <div className="round-end">
        <button className="primary" autoFocus onClick={() => (same ? onStart(scope, name) : onStart({ mode: "daily" }))}>
          {same ? t.summary.more : t.today.back}
        </button>
        <RoundLinks overview={overview} onStart={onStart} />
      </div>
    );
  }
  const topics =
    scope.mode === "topics"
      ? scope.ids
      : scope.mode === "weak"
        ? overview.topics.filter((topic) => topic.state === "weak").map((topic) => topic.id)
        : [];
  return (
    <div className="round-end">
      <div>
        <h3>{none}</h3>
        <p className="muted">{t.roundEnd.rest}</p>
      </div>
      {/* Yazılırken ne olduğunu üstteki satır söyler. */}
      <button className="primary" disabled={writing} onClick={() => mentor.withMentor(() => onWrite(topics))}>
        {t.roundEnd.write}
      </button>
      <RoundLinks overview={overview} onStart={onStart} />
    </div>
  );
}

/** Kullanıcının kendi isteğiyle açtığı tekrar turları. Çözülecek bir şey yoksa görünmez. */
export function RoundLinks({ overview, onStart, small }: Pick<Props, "overview" | "onStart"> & { small?: boolean }) {
  const t = useTexts();
  const { due, mistakes } = overview;
  if (due === 0 && mistakes === 0) return null;
  const look = small ? "secondary small" : "secondary";
  return (
    <>
      {mistakes > 0 && (
        <button className={look} onClick={() => onStart({ mode: "mistakes" })}>
          {t.roundEnd.mistakes(mistakes)}
        </button>
      )}
      {due > 0 && (
        <button className={look} onClick={() => onStart({ mode: "due" })}>
          {t.roundEnd.due(due)}
        </button>
      )}
    </>
  );
}

/** Tur neden kısa geldi; yeni soru varsa `undefined`. */
function noneLeft(scope: Scope, count: number, t: Texts): string | undefined {
  switch (scope.mode) {
    case "daily":
      return count < FULL_ROUND ? t.roundEnd.none.daily : undefined;
    case "weak":
      return count < FULL_ROUND ? t.roundEnd.none.weak : undefined;
    case "topics":
      return count < FULL_ROUND ? t.roundEnd.none.topic : undefined;
    case "exercise":
      return count === 0 ? t.roundEnd.none.exercise : undefined;
    case "due":
    case "mistakes":
      return undefined;
  }
}
