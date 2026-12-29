import type { Question, Topic } from "../api";
import type { Texts } from "../i18n";

/**
 * Sorunun neden geldiği, tek cümle. Yalnızca gerçek kayıttan kurulur: son yanıt ya da konunun
 * ölçülmüş skoru. İkisi de yoksa `undefined` döner ve ekrana bir şey yazılmaz.
 */
export function whyThisQuestion(question: Question, topics: Topic[], t: Texts): string | undefined {
  const { last, related, reason } = question;
  // `numeric: "auto"` 1 gün için "dün", 0 gün için "bugün" yazar.
  const ago = (at: number) => new Intl.RelativeTimeFormat(t.locale, { numeric: "auto" }).format(-daysSince(at), "day");
  if (related) return t.quiz.related[related.outcome](ago(related.at));
  if (last) {
    const wanted = topics.find((topic) => topic.name === question.topic)?.level;
    const other = reason === "due" && wanted !== undefined && question.level !== wanted;
    return [t.quiz.back[last.outcome](ago(last.at)), other && t.level.repeats].filter(Boolean).join(" ");
  }
  // Zamanı gelmiş ama hiç yanıtlanmamış soru yalnızca provadan gelir.
  if (reason === "due") return t.rehearsal.fromRehearsal;
  // Sorunun `topic` alanı konunun adıdır.
  const score = topics.find((topic) => topic.name === question.topic)?.score;
  if (reason === "weak" && score != null) return t.quiz.fromWeak(question.topic, t.common.percent(score));
  return undefined;
}

/** Takvim günü farkı: dün akşamki yanıt, 24 saat dolmasa da "dün"dür. */
function daysSince(at: number): number {
  const midnight = (date: Date) => new Date(date).setHours(0, 0, 0, 0);
  return Math.max(0, Math.round((midnight(new Date()) - midnight(new Date(at * 1000))) / 86_400_000));
}
