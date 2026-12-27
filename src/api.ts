/**
 * Rust tarafıyla tek temas noktası.
 *
 * `invoke("ad", {...})`, src-tauri/src/commands.rs içindeki aynı adlı fonksiyonu çağırır.
 * Buradaki tipler crates/core/src/view.rs ile aynı olmalıdır; orada alan değişirse burası da değişir.
 */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Lang = "tr" | "en";
export type Theme = "system" | "light" | "dark";
export type MentorChoice = "auto" | "claude" | "chatgpt" | "off";
export type Outcome = "solid" | "lucky" | "wrong" | "overconfident";
export type Reason = "due" | "weak" | "new" | "past";

export type Scope = { mode: "daily" } | { mode: "weak" } | { mode: "topics"; ids: string[] };

export type Question = {
  id: string;
  topic: string;
  reason: Reason;
  q: string;
  code: string | null;
  kind: "choice" | "order" | "recall";
  options: string[];
  author: string | null;
};

export type Answer =
  | { kind: "choice"; text: string }
  | { kind: "order"; steps: string[] }
  | { kind: "recall"; covered: number };

export type Video = { url: string; title: string; channel: string };

export type Feedback = {
  outcome: Outcome;
  correct: boolean;
  answer: string | null;
  wrong: { t: string; why: string }[];
  steps: string[];
  explain: string;
  mentor: string;
  next_in_days: number;
  source: string | null;
  videos: Video[];
};

export type Topic = {
  id: string;
  name: string;
  score: number | null;
  seen: number;
  total: number;
  jobs: number;
};

export type Job = {
  company: string;
  role: string;
  from_posting: boolean;
  topics: string[];
  score: number | null;
  measured: number;
};

export type Overview = {
  due: number;
  answered: number;
  streak: number;
  recent_days: boolean[];
  topics: Topic[];
  traps: { topic: string; question: string; explain: string }[];
  jobs: Job[];
};

export type Settings = { lang: Lang; theme: Theme; mentor: MentorChoice; profile: string };

export type MentorStatus = {
  provider: "claude" | "chatgpt";
  installed: boolean;
  signed_in: boolean;
  method: string | null;
};

export type Writing =
  | { state: "started" }
  | { state: "done"; count: number }
  | { state: "failed"; code: ErrorCode; message: string };

export type ErrorCode = "core" | "no_mentor" | "timeout" | "failed" | "bad_output" | "io";
export type Failure = { code: ErrorCode; message: string };

export const api = {
  overview: () => invoke<Overview>("overview"),
  startSession: (scope: Scope) => invoke<Question[]>("start_session", { scope }),
  answer: (id: string, answer: Answer, confident: boolean) =>
    invoke<Feedback>("answer", { id, answer, confident }),
  settings: () => invoke<Settings>("settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  importJobs: (json: string) => invoke<number>("import_jobs", { json }),
  addJobFromPosting: (posting: string) => invoke<void>("add_job_from_posting", { posting }),
  removeJob: (company: string, role: string) => invoke<void>("remove_job", { company, role }),
  removeQuestion: (id: string) => invoke<boolean>("remove_question", { id }),
  mentorStatus: () => invoke<MentorStatus[]>("mentor_status"),
  askMentor: (id: string, text: string) =>
    invoke<{ author: string; answer: string; video: Video | null }>("ask_mentor", { id, text }),
  writeQuestions: () => invoke<void>("write_questions"),
  mcpProgram: () => invoke<string | null>("mcp_program"),
  onWriting: (handle: (event: Writing) => void) =>
    listen<Writing>("writing", (event) => handle(event.payload)),
};

/** Rust'tan gelen hata nesnesi mi, yoksa beklenmeyen bir JavaScript hatası mı? */
export function toFailure(error: unknown): Failure {
  if (typeof error === "object" && error !== null && "code" in error) return error as Failure;
  return { code: "core", message: String(error) };
}
