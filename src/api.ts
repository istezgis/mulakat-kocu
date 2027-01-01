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
/** Seviyelerin tanımı crates/core/src/level.rs içinde. */
export type Level = "easy" | "medium" | "hard";
/** "auto": seviyeyi konunun durumu belirler. */
export type LevelChoice = "auto" | Level;
export type Reason = "due" | "weak" | "new" | "past" | "exercise";

export type Scope = { mode: "daily" } | { mode: "weak" } | { mode: "topics"; ids: string[] }
  | { mode: "exercise"; id: number }
  /** Yalnızca zamanı gelen tekrarlar. */
  | { mode: "due" }
  /** Son yanıtı yanlış olanlar; aynı gün de çözülebilir. */
  | { mode: "mistakes" };

/** Konunun ya da şartın durumu. Sınırları yalnızca Rust bilir: crates/core/src/mastery.rs. */
export type State = "weak" | "growing" | "ready" | "unmeasured";

export type LastAnswer = { at: number; outcome: Outcome };

export type Question = {
  id: string;
  topic: string;
  reason: Reason;
  q: string;
  code: string | null;
  kind: "choice" | "order" | "recall";
  options: string[];
  author: string | null;
  /** Bu soruya verilen son yanıt; `at` Unix saniyesi. */
  last: LastAnswer | null;
  /** Soru yeni, ama tekrar zamanı gelen bir fikri ölçüyor: o fikre verilen son yanıt. */
  related: LastAnswer | null;
  /** null: seviyesi bilinmiyor (eski mentor sorusu). */
  level: Level | null;
  /** İstenen seviyede yeni soru kalmadığı için en yakını geldiyse, istenen seviye. */
  wanted: Level | null;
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
  state: State;
  seen: number;
  total: number;
  jobs: number;
  /** Bu konuda sorulan seviye. */
  level: Level;
  /** Konuya özel seçim; null genel seçimi izler. */
  own_level: LevelChoice | null;
  /** Kullanıcının açtığı konu; yalnızca bunlar silinebilir. */
  own: boolean;
};

/** Kaydedilmemiş iş: belgeden okunmuş ya da elle yazılmış. */
export type JobDraft = { company: string; role: string; from_posting: boolean; topics: string[] };

export type JobDocument = { id: number; name: string; bytes: number };

export type Job = {
  id: number;
  documents: JobDocument[];
  company: string;
  role: string;
  from_posting: boolean;
  topics: string[];
  /** Başvurunun son durumu; bilinmiyorsa alan gelmez. */
  status?: string;
  score: number | null;
  measured: number;
};

export type Overview = {
  /** Bugün çözülebilecek, zamanı gelmiş tekrarlar. */
  due: number;
  /** Son yanıtı yanlış olan sorular. */
  mistakes: number;
  answered: number;
  topics: Topic[];
  traps: { topic: string; question: string; explain: string }[];
  jobs: Job[];
};

export type Settings = {
  lang: Lang;
  theme: Theme;
  mentor: MentorChoice;
  profile: string;
  setup_done: boolean;
  level: LevelChoice;
  /** Yeni soru azalınca mentor arka planda yazsın mı? */
  refill: boolean;
  /** Sesli provada soru kendiliğinden okunsun mu? */
  read_aloud: boolean;
  /** Soruyu okuyan sesin kimliği; boşsa kurulu en doğal ses. */
  voice_tr: string;
  voice_en: string;
  voice_pace: Pace;
  /** Prova ekranındaki özgeçmiş önerisi bir kez gösterilir. */
  profile_offered: boolean;
  /** Sertifikada yazacak ad; mentora gönderilmez. */
  certificate_name: string;
};

/** Bilgisayarda kurulu ses. */
export type Voice = { id: string; name: string; lang: string; natural: boolean; female: boolean | null };

export type MentorStatus = {
  provider: "claude" | "chatgpt";
  installed: boolean;
  signed_in: boolean;
  method: string | null;
};

export type Writing =
  | { state: "started" }
  | { state: "done"; count: number }
  | { state: "failed"; code: ErrorCode; message: string }
  /** Kendiliğinden başlayan yazım soru ekleyemedi; nedeni Ayarlar'da. */
  | { state: "stopped" };

/** Arka planda soru yazmanın bugünkü durumu. */
export type Refill = {
  added: number;
  batches: number;
  max: number;
  /** Neden bekliyor: haftalık hak azaldı ya da okunamadı. */
  hold: "limit" | "short" | "unknown" | null;
  error: ErrorCode | null;
};

/** `found_by`: konuları kim buldu. "words" yalnızca kelime eşleşmesidir, ekranda öyle yazılır. */
export type ReadJobs = { jobs: JobDraft[]; found_by: "mentor" | "words" | "list" };

export type NewExercise = {
  id: number;
  title: string;
  asked: number;
  /** Denetimden geçen soru sayısı. */
  passed: number;
  /** "ready": mentor bağlı değildi, hazır sorulardan kuruldu. */
  source: "mentor" | "ready";
  /** Hazır sorulardan kurulduysa: istenen seviyede olmayan soru sayısı. */
  other_level: number;
};

export type ScoreRow = {
  id: string;
  name: string;
  score: number | null;
  state: State;
  /** Bu konuda şu an sorulan seviye. */
  level: Level;
  answered: number;
  questions: number;
  accuracy: number | null;
  overconfident: number;
  /** Unix saniyesi. */
  last: number | null;
  change: number | null;
};
export type PastExercise = {
  id: number;
  title: string;
  at: number;
  total: number;
  answered: number;
  correct: number;
};
export type ScoreBoard = {
  answered: number;
  accuracy: number | null;
  overconfident: number;
  topics: ScoreRow[];
  exercises: PastExercise[];
};

export type Need = "must" | "nice";
export type Requirement = {
  id: number;
  text: string;
  need: Need;
  years: number | null;
  quote: string;
  topic: string | null;
  met: boolean | null;
};
export type RequirementRow = {
  /** Mentor şart çıkarmadıysa satır işin konusundan gelir ve `requirement` boştur. */
  requirement: Requirement | null;
  topic: string;
  text: string;
  need: Need;
  score: number | null;
  /** Kaç quiz yanıtı ve kaç vaka ölçütüyle ölçüldü. */
  answered: number;
  case_marks: number;
  state: State;
};
export type JobReadiness = {
  job: number;
  company: string;
  role: string;
  score: number | null;
  state: State;
  /** Ağırlığın ölçülmemiş payı, 0 ile 1 arası. */
  unmeasured: number;
  rows: RequirementRow[];
  /** Quizle ölçülemeyen şartlar; skora katılmaz. */
  others: Requirement[];
  /** En büyük açık ve o konunun kaç işte istendiği. */
  gap: { text: string; topic: string; jobs: number } | null;
  /** Değerlendirilmiş son prova; skora katılmaz. */
  rehearsal: { at: number; score: number; count: number } | null;
};

/** Kaynaklı tek bir bilgi. `date`: sayfanın kendi tarihi, "2026-11" ya da "2026-11-03". */
export type Fact = { text: string; url: string; date: string | null };
export type Company = {
  name: string;
  at: number;
  author: string;
  lang: Lang;
  /** "agency": aracı firma. "unclear": hangi şirket olduğu anlaşılamadı. İkisinde de listeler boştur. */
  found: "employer" | "agency" | "unclear";
  about: Fact[];
  products: Fact[];
  technologies: Fact[];
  news: Fact[];
  reasons: Fact[];
};
export type CompanyView = {
  /** Adı belli olmayan işveren aranmaz. */
  skip: "hidden" | "client" | null;
  company: Company | null;
  /** 30 günden eski. */
  stale: boolean;
};

export type Criterion = { name: string; expect: string; topic: string | null };
export type Case = {
  id: string;
  title: string;
  situation: string;
  constraints: string[];
  question: string;
  hint: string;
  rubric: Criterion[];
  strong_answer: string;
  author: string | null;
  /** null: hazır ya da eski vaka. */
  level: Level | null;
};
export type CaseTurn = { asked: string; answer: string };
export type Mark = { name: string; topic: string | null; points: number; quote: string; missing: string };
export type CaseResult = {
  case: string;
  title: string;
  job: number | null;
  at: number;
  graded_by: string | null;
  marks: Mark[];
};

/** Prova: crates/core/src/rehearsal.rs. */
/** Bir sorunun neden kötü bulunduğu. */
export type BadQuestion = "easy" | "irrelevant" | "unclear";
export type RehearsalFormat = "written" | "voice" | "video";
export type RehearsalKind = "intro" | "technical" | "case" | "mixed";
export type RehearsalSetup = {
  /** null: iş sonradan silindi. */
  job: number | null;
  /** Provanın dili; arayüzün dilinden bağımsız. */
  lang: Lang;
  format: RehearsalFormat;
  kind: RehearsalKind;
  minutes: number;
};
/** Bu bilgisayarda ölçülür; ses tonu ya da telaffuz değerlendirilmez. */
export type Speech = {
  seconds: number;
  words: number;
  per_minute: number | null;
  fillers: { word: string; times: number }[];
};
export type RehearsalReply = {
  /** Ana sorunun sırası, 0'dan başlar. */
  question: number;
  asked: string;
  follow_up: boolean;
  /** Boş: soru geçildi. */
  text: string;
  seconds: number;
  speech: Speech | null;
};
export type RehearsalReview = {
  question: number;
  points: number;
  good: string;
  missing: string;
  strong: string;
  fixes: { said: string; better: string; why: string }[];
};
export type Rehearsal = {
  id: number;
  at: number;
  setup: RehearsalSetup;
  company: string;
  role: string;
  step: { at: "ask"; asked: string; follow_up: boolean; number: number; total: number } | { at: "deciding" } | { at: "done" };
  /** Cevaplarken geçen saniye. */
  spent: number;
  replies: RehearsalReply[];
  score: number | null;
  report: { author: string; at: number; summary: string; reviews: RehearsalReview[] } | null;
  /** Soru → konusu. */
  topics: (string | null)[];
  /** Tekrara eklenmiş sorular. */
  repeated: number[];
};

export type Provider = MentorStatus["provider"];
/** Kurulacak program: onay ekranında gösterilir. */
export type InstallInfo = { program: string; publisher: string; source: string };
export type ConnectStep =
  | { step: "installing" }
  | { step: "opening" }
  /** `page`: tarayıcı açılmadıysa düğmeyle açılabilir. `code`: sayfa bir kod verirse yapıştırılabilir. */
  | { step: "waiting"; page: boolean; code: boolean };
/** Sesli cevap: tanımanın yazdığı, düzeltilmemiş metin ve konuşma süresi. */
export type Heard = { text: string; seconds: number };
/** Konuşma tanıma dosyası. `have`: inen bölüm. */
export type VoiceFile = { size: "large" | "small"; bytes: number; have: number; ready: boolean };

/** Uzun süren ve iptal edilebilen işler. Son ikisi mentoru kullanmaz. */
export type Pace = "slow" | "normal" | "fast";

/** Doğal ses: durumu ve lisansı. `supported`: bu işlemcide çalışır mı? */
export type NaturalVoice = { supported: boolean; bytes: number; have: number; ready: boolean; license: string };

export type Work = "connect" | "exercise" | "posting" | "requirements" | "company" | "case" | "rehearsal" | "talk" | "voice" | "natural" | "hearing";
/** Token harcayan işler; adları src-tauri/src/work.rs ve background.rs yazar. */
export type Spender = Exclude<Work, "connect" | "voice" | "natural" | "hearing"> | "questions";

/** Bir kullanım sınırı. Zamanı Codex sayı, Claude yazı olarak verir. */
export type Limit = {
  /** 300: beş saatlik, 10080: haftalık. */
  minutes: number | null;
  model: string | null;
  used_percent: number;
  resets_at: number | null;
  resets_text: string | null;
};
export type Account = { signed_in: boolean; email: string | null; plan: string | null; limits: Limit[] };

export type UsageRow = {
  provider: MentorStatus["provider"];
  work: Spender;
  requests: number;
  failed: number;
  /** Token sayısı bildirilmeyen istekler; toplamlara girmez. */
  uncounted: number;
  /** Önbellekten okunanlar hariç girdi. */
  input: number;
  cached: number;
  output: number;
};
export type Usage = { today: UsageRow[]; week: UsageRow[]; total: UsageRow[]; since: number | null };

export type ErrorCode =
  | "core"
  | "no_mentor"
  | "timeout"
  | "limit"
  | "signed_out"
  | "model"
  | "offline"
  | "failed"
  | "bad_output"
  | "budget"
  | "io"
  | "cancelled"
  | "not_installed"
  | "install_failed"
  | "connect_timeout"
  | "connect_failed"
  | "sign_out_failed"
  | "crashed"
  | "db_locked"
  | "db_full"
  | "db_broken"
  | "db_closed"
  | "doc_too_big"
  | "doc_unsupported"
  | "doc_locked"
  | "doc_broken"
  | "doc_no_text"
  | "voice_missing"
  | "voice_broken"
  | "natural_broken"
  | "voice_download"
  | "voice_silent"
  | "voice_failed"
  // Bunları Rust değil, tarayıcının izin ve aygıt hatasına bakan recorder.ts verir.
  | "microphone_denied"
  | "microphone_missing"
  | "microphone_busy"
  | "camera_denied"
  | "camera_missing"
  | "camera_busy";
/** "install": kullanıcı kurulumu onayladı. "again": oturum düştü, girişli görünse de yeniden giriş. */
export type ConnectHow = "installed" | "install" | "again";
export type Failure = { code: ErrorCode; message: string };

/** Dosyanın baytlarını gönderir. Ad başlıkta gider; başlıklar yalnızca ASCII taşıdığı için kodlanır. */
const upload = async <T>(command: string, file: File, headers: Record<string, string> = {}) =>
  invoke<T>(command, new Uint8Array(await file.arrayBuffer()), {
    headers: { name: encodeURIComponent(file.name), ...headers },
  });

/** Dersteki şema. Her parçanın kimliği vardır; anlatım `on` ile o parçayı işaretler. */
export type Visual =
  | { kind: "flow"; rows: VisualPart[][]; back: string | null }
  | { kind: "layers"; items: VisualPart[] }
  | { kind: "compare"; columns: { id: string; t: string; items: string[] }[] }
  | { kind: "bars"; unit: string; bars: { id: string; t: string; v: number }[] }
  /** `marks`: ilk ve son satır, 1'den başlar. */
  | { kind: "code"; code: string; marks: Record<string, [number, number]> }
  | { kind: "table"; head: string[]; rows: { id: string; cells: string[] }[] }
  /** Noktalar iki eksende de 0 ile 100 arasındadır. */
  | { kind: "curve"; x: string; y: string; lines: { id: string; t: string; points: [number, number][] }[] };
export type VisualPart = { id: string; t: string; s: string | null };
export type Slide = { title: string; visual: Visual; say: { t: string; on: string | null }[] };
/** Doğru cevabı taşımaz; cevap yanıttan sonra gelir. */
export type CourseQuestion = { id: string; module: string; q: string; code: string | null; options: string[] };
export type Verdict = {
  id: string;
  q: string;
  picked: string;
  correct: boolean;
  answer: string;
  /** Seçilen şık yanlışsa nedeni. */
  why: string | null;
  explain: string;
};
export type Lesson = {
  id: string;
  title: string;
  module: string;
  slides: Slide[];
  /** Önceki derslerden, ders başlamadan sorulan soru. */
  recall: CourseQuestion | null;
  check: CourseQuestion;
};
export type CourseExam = {
  id: string;
  questions: number;
  passed: boolean;
  /** Yarıda bırakıldı; yanıtlar duruyor. */
  started: boolean;
  last: { correct: number; total: number; at: number } | null;
};
export type CourseModule = {
  id: string;
  title: string;
  goal: string;
  /** `unmeasured`: henüz başlanmadı. */
  state: State;
  lessons: { id: string; title: string; minutes: number; done: boolean; started: boolean }[];
  exam: CourseExam;
  lab: { task: string; done: string[]; fault: string };
  lab_done: boolean;
  sources: { title: string; url: string }[];
};
export type CoursePath = { id: string; title: string; goal: string; modules: CourseModule[]; exam: CourseExam };
export type ExamResult = { correct: number; total: number; passed: boolean; items: Verdict[] };

export type CareerProject = {
  id: string;
  /** Sertifikası bu projeyi isteyen eğitim. */
  path: string | null;
  title: string;
  brief: string;
  steps: string[];
  done: string[];
  show: string;
};
export type Share = "leads" | "shares" | "knows";
export type CareerCertificate = {
  /** Eğitimin kimliği ya da `all`. */
  id: string;
  needs: { kind: "module" | "final" | "project" | "certificate"; id: string; done: boolean }[];
  /** Son koşulun tamamlandığı an. */
  earned: number | null;
};
/** Meslekler, dört eğitimi kapsayan seviyeler, projeler ve sertifikalar. */
export type Career = {
  stages: { id: string; title: string; goal: string; modules: string[]; projects: CareerProject[] }[];
  roles: {
    path: string;
    /** Mesleğin adı; eğitimin adından farklı olabilir. */
    title: string;
    short: string;
    question: string;
    about: string;
    owns: string[];
    makes: string[];
    leaves: string[];
    judged: string;
    trap: string;
    scene: string;
  }[];
  /** `parts`, `roles` ile aynı sırada. */
  phases: { title: string; work: { title: string; parts: Share[]; module: string; note: string }[] }[];
  others: { title: string; does: string }[];
  sources: { title: string; url: string }[];
  projects_done: string[];
  certificates: CareerCertificate[];
};

export const api = {
  overview: () => invoke<Overview>("overview"),
  startSession: (scope: Scope) => invoke<Question[]>("start_session", { scope }),
  /** Soru ekrana geldi. Yanıtlanmazsa sonraki turda öne geçmez. */
  questionShown: (id: string) => invoke<void>("question_shown", { id }),
  answer: (id: string, answer: Answer, confident: boolean, exercise: number | null) =>
    invoke<Feedback>("answer", { id, answer, confident, exercise }),
  settings: () => invoke<Settings>("settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),

  courses: () => invoke<CoursePath[]>("courses"),
  lesson: (id: string) => invoke<Lesson>("lesson", { id }),
  answerCourse: (id: string, picked: string) => invoke<Verdict>("answer_course", { id, picked }),
  finishLesson: (id: string) => invoke<void>("finish_lesson", { id }),
  /** Yarıda bırakılan yer. `id`: `lesson:…`, `exam:…` ya da `final:…`. Biçimini ekran belirler. */
  coursePlace: (id: string) => invoke<string | null>("course_place", { id }),
  saveCoursePlace: (id: string, place: string) => invoke<void>("save_course_place", { id, place }),
  markLab: (module: string, done: boolean) => invoke<void>("mark_lab", { module, done }),
  career: () => invoke<Career>("career"),
  printCertificate: () => invoke<void>("print_certificate"),
  markProject: (id: string, done: boolean) => invoke<void>("mark_project", { id, done }),
  courseExam: (id: string) => invoke<CourseQuestion[]>("course_exam", { id }),
  /** `answers`: soru kimliği ve seçilen şık. */
  gradeCourseExam: (id: string, answers: [string, string][]) => invoke<ExamResult>("grade_course_exam", { id, answers }),

  /** Belgeden (PDF, DOCX, TXT, MD) ya da iş listesinden (JSON) taslak çıkarır; hiçbir şey kaydetmez. */
  readJobs: (file: File) => upload<ReadJobs>("read_jobs", file),
  /** Aynı şirket ve rol varsa yenisini açmaz. İşin kimliğini döndürür. */
  addJob: (job: JobDraft) => invoke<number>("add_job", { job }),
  updateJob: (id: number, job: JobDraft) => invoke<void>("update_job", { id, job }),
  removeJob: (id: number) => invoke<void>("remove_job", { id }),
  /** Belgeyi işe bağlar; metninden işe kaç yeni konu eklendiğini döndürür. */
  attachDocument: (job: number, file: File) =>
    upload<number>("attach_document", file, { job: String(job) }),
  openDocument: (id: number) => invoke<void>("open_document", { id }),
  removeDocument: (id: number) => invoke<void>("remove_document", { id }),

  /** Mentor işin belgelerinden şartları çıkarır ve kaydeder. */
  readRequirements: (job: number) => invoke<void>("read_requirements", { job }),
  updateRequirement: (requirement: Requirement) => invoke<void>("update_requirement", { requirement }),
  removeRequirement: (id: number) => invoke<void>("remove_requirement", { id }),
  company: (job: number) => invoke<CompanyView>("company", { job }),
  /** Mentor internette araştırır; bir dakika kadar sürer. */
  researchCompany: (job: number) => invoke<CompanyView>("research_company", { job }),
  readiness: () => invoke<JobReadiness[]>("readiness"),

  createExercise: (text: string, count: number, level: LevelChoice) =>
    invoke<NewExercise>("create_exercise", { text, count, level }),
  removeTopic: (id: string) => invoke<boolean>("remove_topic", { id }),
  scoreBoard: () => invoke<ScoreBoard>("score_board"),

  /** `job` boşsa hazır vakalar, doluysa önce o iş için yazılanlar. */
  cases: (job: number | null) => invoke<Case[]>("cases", { job }),
  createCase: (job: number, level: LevelChoice) => invoke<Case>("create_case", { job, level }),
  /** null: konu genel seviyeyi izler. */
  setTopicLevel: (topic: string, level: LevelChoice | null) => invoke<void>("set_topic_level", { topic, level }),
  /** Mentorun takip sorusu; en fazla iki kez çağrılır. `null`: soracak bir şeyi kalmadı. */
  followUp: (id: string, job: number | null, turns: CaseTurn[]) =>
    invoke<string | null>("follow_up", { id, job, turns }),
  gradeCase: (id: string, job: number | null, turns: CaseTurn[]) =>
    invoke<CaseResult>("grade_case", { id, job, turns }),
  /** Mentorsuz: kullanıcı ölçütleri kendisi puanlar. */
  saveCaseResult: (id: string, job: number | null, points: number[]) =>
    invoke<CaseResult>("save_case_result", { id, job, points }),
  caseResults: () => invoke<CaseResult[]>("case_results"),

  /** Mentor soruları yazar; bir dakikaya yakın sürebilir. */
  startRehearsal: (setup: RehearsalSetup) => invoke<Rehearsal>("start_rehearsal", { setup }),
  /** Boş `text` soruyu geçer. `seconds`: soruda geçen süre. */
  answerRehearsal: (id: number, text: string, seconds: number, heard: Heard | null) =>
    invoke<Rehearsal>("answer_rehearsal", { id, text, seconds, heard }),
  /** Mentor yeni soru yazar; takip sorusuysa yazmadan sıradakine geçilir. */
  replaceRehearsalQuestion: (id: number, why: BadQuestion) =>
    invoke<Rehearsal>("replace_rehearsal_question", { id, why }),
  /** Adım "deciding" iken çağrılır. `skip`: mentora sormadan sıradaki soruya geç. */
  followUpRehearsal: (id: number, skip: boolean) => invoke<Rehearsal>("follow_up_rehearsal", { id, skip }),
  endRehearsal: (id: number) => invoke<Rehearsal>("end_rehearsal", { id }),
  gradeRehearsal: (id: number) => invoke<Rehearsal>("grade_rehearsal", { id }),
  /** Mac dışında boş döner. */
  voices: (lang: Lang) => invoke<Voice[]>("voices", { lang }),
  /** Okuma bitince ya da durdurulunca döner. Boş `voice`: en doğal ses. Doğal ses okuyamadıysa nedeninin kodu döner; o zaman sistemin sesi okumuştur. */
  speak: (text: string, lang: Lang, voice: string, pace: Pace) => invoke<string | null>("speak", { text, lang, voice, pace }),
  hush: () => invoke<void>("hush"),
  rehearsals: () => invoke<Rehearsal[]>("rehearsals"),
  removeRehearsal: (id: number) => invoke<void>("remove_rehearsal", { id }),
  /** Soru yarından itibaren tekrarlarda sorulur. */
  repeatRehearsalQuestion: (id: number, question: number) =>
    invoke<Rehearsal>("repeat_rehearsal_question", { id, question }),

  naturalVoice: () => invoke<NaturalVoice>("natural_voice"),
  downloadNatural: () => invoke<NaturalVoice>("download_natural"),
  removeNatural: () => invoke<NaturalVoice>("remove_natural"),
  /** İnen bayt. */
  onNaturalProgress: (handle: (have: number) => void) => listen<number>("natural", (event) => handle(event.payload)),
  voiceFiles: () => invoke<VoiceFile[]>("voice_files"),
  downloadVoice: (size: VoiceFile["size"]) => invoke<VoiceFile[]>("download_voice", { size }),
  removeVoice: (size: VoiceFile["size"]) => invoke<VoiceFile[]>("remove_voice", { size }),
  onVoiceProgress: (handle: (step: { size: VoiceFile["size"]; have: number }) => void) =>
    listen<{ size: VoiceFile["size"]; have: number }>("voice", (event) => handle(event.payload)),
  /** 16 kHz, tek kanal, 16 bit ham ses. Bu bilgisayarda yazıya çevrilir. */
  transcribe: (sound: Uint8Array, lang: Lang) => invoke<string>("transcribe", sound, { headers: { lang } }),
  /** Videoyu Filmler/TUTOD klasörüne yazar, dosya adını döner. */
  keepRecording: async (film: Blob, number: number) => {
    const now = new Date();
    const two = (n: number) => String(n).padStart(2, "0");
    const day = `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
    return invoke<string>("keep_recording", new Uint8Array(await film.arrayBuffer()), {
      headers: {
        name: `${day} ${two(now.getHours())}.${two(now.getMinutes())} ${number}`,
        kind: film.type.includes("webm") ? "webm" : "mp4",
      },
    });
  },
  showRecordings: () => invoke<void>("show_recordings"),

  installInfo: (provider: Provider) => invoke<InstallInfo>("install_info", { provider }),
  /** Giriş bitene kadar sürer. */
  connect: (provider: Provider, how: ConnectHow) => invoke<MentorStatus>("connect", { provider, how }),
  sendConnectCode: (code: string) => invoke<void>("send_connect_code", { code }),
  openConnectPage: () => invoke<void>("open_connect_page"),
  cancel: (work: Work) => invoke<void>("cancel", { work }),
  onConnectStep: (handle: (step: ConnectStep) => void) =>
    listen<ConnectStep>("connect", (event) => handle(event.payload)),
  /** Egzersiz yazılırken: hangi aşamada. */
  onExerciseStep: (handle: (step: "writing" | "checking") => void) =>
    listen<"writing" | "checking">("exercise", (event) => handle(event.payload)),

  /** Bağlı hesap ve kalan kullanım; birkaç saniye sürebilir, kullanım hakkından düşmez. */
  mentorAccount: (provider: Provider) => invoke<Account>("mentor_account", { provider }),
  mentorUsage: (today: number, week: number) => invoke<Usage>("mentor_usage", { today, week }),
  mentorBusy: () => invoke<boolean>("mentor_busy"),
  signOut: (provider: Provider) => invoke<MentorStatus>("sign_out", { provider }),
  openUsagePage: (provider: Provider) => invoke<void>("open_usage_page", { provider }),

  removeQuestion: (id: string) => invoke<boolean>("remove_question", { id }),
  mentorStatus: () => invoke<MentorStatus[]>("mentor_status"),
  askMentor: (id: string, text: string) =>
    invoke<{ author: string; answer: string; video: Video | null }>("ask_mentor", { id, text }),
  /** `topics` boşsa yeni sorusu azalan konular seçilir. */
  writeQuestions: (topics: string[]) => invoke<void>("write_questions", { topics }),
  refill: () => invoke<Refill>("refill"),
  onWriting: (handle: (event: Writing) => void) =>
    listen<Writing>("writing", (event) => handle(event.payload)),
};

/** Rust'tan gelen hata nesnesi mi, yoksa beklenmeyen bir JavaScript hatası mı? */
export function toFailure(error: unknown): Failure {
  if (typeof error === "object" && error !== null && "code" in error) return error as Failure;
  return { code: "core", message: String(error) };
}
