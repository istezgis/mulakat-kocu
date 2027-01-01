/**
 * Arayüzü gerçek bileşenlerle çalıştırır; yalnızca Rust tarafı taklit edilir.
 * Çağrılar komut adı, argüman ve başlıklarıyla kaydedilir, böylece sözleşme de denetlenir.
 */
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type {
  Career,
  Case,
  CaseResult,
  Company,
  CourseModule,
  CoursePath,
  CourseQuestion,
  ErrorCode,
  Feedback,
  Lesson,
  MentorStatus,
  Overview,
  Question,
  Rehearsal,
  ScoreBoard,
  ScoreRow,
  Settings,
  Topic,
  Verdict,
  VoiceFile,
} from "./api";
import { App } from "./App";
import { systemTexts, texts } from "./i18n";
import { readReset } from "./mentor/resets";

const settings: Settings = {
  lang: "tr", theme: "dark", mentor: "auto", profile: "", setup_done: true, level: "auto",
  refill: true,
  read_aloud: true,
  voice_tr: "",
  voice_en: "",
  voice_pace: "normal",
  profile_offered: true,
  certificate_name: "",
};
const topic = (id: string, name: string, score: number | null): Topic => ({
  id,
  name,
  score,
  state: score === null ? "unmeasured" : score < 0.5 ? "weak" : "ready",
  seen: 4,
  total: 6,
  jobs: 0,
  level: score === null ? "medium" : score < 0.5 ? "easy" : "hard",
  own_level: null,
  own: false,
});
const overview: Overview = {
  due: 2,
  mistakes: 0,
  answered: 9,
  topics: [topic("sql", "SQL", 0.3), topic("csharp", "C#", 0.8)],
  traps: [],
  jobs: [],
};
const base = { topic: "SQL", reason: "due", code: null, author: null, last: null, related: null, level: "easy", wanted: null } as const;
const choice: Question = { ...base, id: "q1", q: "Hangisi?", kind: "choice", options: ["elma", "armut"] };
const order: Question = { ...base, id: "q2", q: "Sırala", kind: "order", options: ["iki", "bir"] };
const recall: Question = {
  ...base,
  id: "q3",
  q: "Anlat",
  kind: "recall",
  options: ["nokta 1", "nokta 2"],
  author: "Claude",
};
const feedback: Feedback = {
  outcome: "overconfident",
  correct: false,
  answer: "armut",
  wrong: [{ t: "elma", why: "Çünkü elma değil." }],
  steps: ["bir", "iki"],
  explain: "Açıklama metni",
  mentor: "Mentor notu",
  next_in_days: 0.5,
  source: null,
  videos: [{ url: "https://www.youtube.com/watch?v=8aGhZQkoFbQ", title: "Video", channel: "Kanal" }],
};
const claude: MentorStatus = { provider: "claude", installed: true, signed_in: true, method: null };
const noMentor: MentorStatus[] = [
  { ...claude, signed_in: false },
  { provider: "chatgpt", installed: false, signed_in: false, method: null },
];
const board: ScoreBoard = { answered: 0, accuracy: null, overconfident: 0, topics: [], exercises: [] };
const vaka: Case = {
  id: "case-1",
  title: "Çift ödeme",
  situation: "Durum metni",
  constraints: ["Kısıt"],
  question: "Nasıl önlersin?",
  hint: "İpucu metni",
  rubric: [
    { name: "Birinci ölçüt", expect: "Beklenen bir", topic: "sql" },
    { name: "İkinci ölçüt", expect: "Beklenen iki", topic: null },
  ],
  strong_answer: "Güçlü cevap metni",
  author: null,
  level: null,
};
const result: CaseResult = {
  case: "case-1",
  title: "Çift ödeme",
  job: null,
  at: 1_700_000_000,
  graded_by: "Claude",
  marks: [
    { name: "Birinci ölçüt", topic: "sql", points: 3, quote: "alıntı", missing: "eksik söz" },
    { name: "İkinci ölçüt", topic: null, points: 1, quote: "", missing: "" },
  ],
};

const ready: VoiceFile = { size: "large", bytes: 574_041_195, have: 574_041_195, ready: true };
const small: VoiceFile = { size: "small", bytes: 190_085_487, have: 0, ready: false };

type Call = { command: string; args: unknown; headers: Record<string, string> | undefined };
let calls: Call[];
/** Komutların taklit yanıtları; her test yalnızca kendine gerekeni değiştirir. */
let answers: Record<string, (args: Record<string, unknown>) => unknown>;

beforeEach(() => {
  calls = [];
  answers = {
    settings: () => settings,
    overview: () => overview,
    start_session: () => [choice, order, recall],
    answer: () => feedback,
    mentor_status: () => noMentor,
    readiness: () => [],
    company: () => ({ skip: null, company: null, stale: false }),
    score_board: () => board,
    cases: () => [vaka],
    case_results: () => [],
    rehearsals: () => [],
    voices: () => [],
    voice_files: () => [ready, small],
    natural_voice: () => ({ supported: false, bytes: 1, have: 0, ready: false, license: "" }),
    remove_question: () => true,
    refill: () => ({ added: 0, batches: 0, max: 2, hold: null, error: null }),
  };
  window.scrollTo = vi.fn() as typeof window.scrollTo;
  mockWindows("main");
  mockIPC((command, args) => answers[command]?.(args as Record<string, unknown>) ?? null, { shouldMockEvents: true });
  // `mockIPC` başlıkları iletmez; yükleme sözleşmesi başlıkta olduğu için araya girilir.
  const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: (...all: unknown[]) => unknown } })
    .__TAURI_INTERNALS__;
  const invoke = internals.invoke;
  internals.invoke = (command, args, options) => {
    const headers = (options as { headers?: Record<string, string> } | undefined)?.headers;
    calls.push({ command: command as string, args, headers });
    return invoke(command, args, options);
  };
});
afterEach(cleanup);

const press = (key: string, target: Element = document.body) => fireEvent.keyDown(target, { key });
/** Şıkkı tuşla seçer. Yük altında soru, tuş dinleyicisinden bir an önce çizilebilir; seçilene kadar yineler. */
const pick = (key: string, option: RegExp) =>
  waitFor(() => {
    press(key);
    expect(screen.getByRole("radio", { name: option })).toHaveProperty("checked", true);
  });
const called = (command: string) => calls.filter((call) => call.command === command).map((call) => call.args);
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const click = async (name: string | RegExp) => fireEvent.click(await screen.findByRole("button", { name }));
const goTo = async (name: string) =>
  fireEvent.click(within(await screen.findByRole("navigation")).getByRole("button", { name }));
const step = (payload: unknown) => act(async () => void (await emit("connect", payload)));
/** Testin istediği anda biten iş. */
function later<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

test("ilk soru doğrudan ekrandadır, tur baştan sona yürür ve yanıtlar doğru biçimde gönderilir", async () => {
  render(<App />);
  await screen.findByRole("heading", { name: "Hangisi?" });
  expect(called("start_session")).toEqual([{ scope: { mode: "daily" } }]);

  // Çoktan seçmeli, klavyeyle: şık seçilmeden Enter bir şey göndermez.
  press("Enter");
  expect(called("answer")).toHaveLength(0);
  await pick("a", /elma/);
  press("Enter");
  await screen.findByText("Yanlış, üstelik emindin");
  screen.getByText("Çünkü elma değil.");
  screen.getByText("Doğru cevap");
  screen.getByText("Senin seçimin, yanlış");
  screen.getByText("En erken yarın yeniden sorulacak.");
  await click("Sonraki");

  // Sıralama, tıklayarak; T: tahmin.
  const options = (await screen.findByRole("heading", { name: "Sırala" })).closest("section") ?? document.body;
  fireEvent.click(within(options).getByRole("button", { name: /bir$/ }));
  fireEvent.click(within(options).getByRole("button", { name: /iki$/ }));
  press("t");
  await screen.findByText("Doğru sıra");
  await click("Sonraki");

  await click("Beklenen noktaları göster");
  fireEvent.click(screen.getByLabelText("nokta 2"));
  await click("Kaydet");
  await screen.findByText("Açıklama metni");

  expect(called("answer")).toEqual([
    { id: "q1", answer: { kind: "choice", text: "elma" }, confident: true, exercise: null },
    { id: "q2", answer: { kind: "order", steps: ["bir", "iki"] }, confident: false, exercise: null },
    { id: "q3", answer: { kind: "recall", covered: 1 }, confident: true, exercise: null },
  ]);
  await click("Turu bitir");
  await screen.findByRole("heading", { name: "3 sorudan 0 doğru" });
});

test("sorunun neden geldiği yalnızca gerçek kayıttan yazılır", async () => {
  const at = Math.floor(Date.now() / 1000) - 3 * 86_400;
  answers.start_session = () => [{ ...choice, last: { at, outcome: "overconfident" } }];
  render(<App />);
  await screen.findByText("Bu soru geri geldi, çünkü 3 gün önce emin olup yanılmıştın.");
  cleanup();
  answers.start_session = () => [{ ...choice, reason: "weak" }];
  render(<App />);
  await screen.findByText("SQL skorun %30, bu soru o yüzden geldi.");
  cleanup();
  answers.start_session = () => [{ ...choice, reason: "new" }];
  render(<App />);
  await screen.findByRole("heading", { name: "Hangisi?" });
  expect(screen.queryByText(/geri geldi|o yüzden/)).toBeNull();
});

test("alt bant konuları durumuna göre gruplar, basınca o konu çalışılır", async () => {
  answers.overview = () => ({ ...overview, topics: [...overview.topics, topic("rust", "Rust", null)] });
  render(<App />);
  const weak = await screen.findByRole("region", { name: "Zayıf" });
  within(weak).getByRole("button", { name: "SQL: Çalış" });
  within(screen.getByRole("region", { name: "Gelişiyor" })).getByText("Şimdilik boş.");
  within(screen.getByRole("region", { name: "Hazır" })).getByRole("button", { name: "C#: Çalış" });
  screen.getByText(/Ölçülmedi: 1 konu/);
  fireEvent.click(within(weak).getByRole("button", { name: "SQL: Çalış" }));
  await screen.findByRole("heading", { name: "SQL turu" });
  expect(called("start_session").at(-1)).toEqual({ scope: { mode: "topics", ids: ["sql"] } });
});

test("çok iş varken liste daralır, aramayla bulunan iş açılır", async () => {
  const jobs = Array.from({ length: 30 }, (_, id) => ({
    id: id + 1,
    company: `Şirket ${id + 1}`,
    role: "Geliştirici",
    from_posting: true,
    topics: ["sql"],
    documents: [],
    score: null,
    measured: 0,
  }));
  answers.overview = () => ({ ...overview, jobs });
  render(<App />);
  await goTo("İşler");
  await screen.findByRole("heading", { name: "Şirket 1 için henüz ölçülmedi" });
  expect(screen.queryByRole("button", { name: "Şirket 27" })).toBeNull();
  await click("22 iş daha");
  fireEvent.change(screen.getByLabelText("Şirket ya da rol ara"), { target: { value: "şirket 27" } });
  expect(screen.queryByRole("button", { name: "Şirket 1" })).toBeNull();
  await click("Şirket 27");
  await click("Daralt");
  // Daraltınca da seçili iş görünür kalır.
  expect(button("Şirket 27").getAttribute("aria-pressed")).toBe("true");
});

test("sekme değişince yarım tur kaybolmaz", async () => {
  render(<App />);
  await screen.findByRole("heading", { name: "Hangisi?" });
  await pick("a", /elma/);
  press("Enter");
  await click("Sonraki");
  await screen.findByRole("heading", { name: "Sırala" });
  await goTo("Konular");
  await screen.findByRole("heading", { name: "Konular", level: 1 });
  await goTo("Bugün");
  screen.getByRole("heading", { name: "Sırala" });
  expect(called("start_session")).toHaveLength(1);
});

test("odak başka bir denetimdeyken tuşlar soruya gitmez", async () => {
  render(<App />);
  await screen.findByRole("heading", { name: "Hangisi?" });
  await pick("a", /elma/);
  await click("Egzersiz oluştur");
  press("Enter", screen.getByLabelText("Ne çalışmak istiyorsun?"));
  press("Enter", button("Ayarlar"));
  press("b", screen.getByLabelText("Ne çalışmak istiyorsun?"));
  expect(called("answer")).toHaveLength(0);
  // Şıkkın kendisi sorunun parçasıdır.
  press("Enter", screen.getByRole("radio", { name: /elma/ }));
  await waitFor(() => expect(called("answer")).toHaveLength(1));
  expect(called("answer")[0]).toMatchObject({ answer: { text: "elma" } });
});

test("mentor sorusu kaldırılınca özetten de düşer", async () => {
  answers.start_session = () => [recall];
  render(<App />);
  await click("Beklenen noktaları göster");
  await click("Kaydet");
  await click("Soru hatalı, kaldır");
  await screen.findByText("Soru kaldırıldı ve sonucu silindi.");
  await click("Turu bitir");
  await screen.findByRole("heading", { name: "0 sorudan 0 doğru" });
});

test("girişsiz yol: mentor seçmeden devam edilir ve ilk soru gelir", async () => {
  answers.settings = () => ({ ...settings, setup_done: false });
  render(<App />);
  await screen.findByRole("heading", { name: "Mentorunu seç" });
  expect(called("start_session")).toHaveLength(0);
  await click("Şimdilik mentorsuz devam et");
  await screen.findByRole("heading", { name: "Hangisi?" });
  expect(called("save_settings")).toEqual([{ settings: { ...settings, setup_done: true } }]);
  expect(called("connect")).toHaveLength(0);
});

test("bağlanma: onaysız kurulum yok, adımlar olaylarla ilerler, yazılan kod silinmez", async () => {
  const connecting = later<MentorStatus>();
  answers.settings = () => ({ ...settings, setup_done: false });
  answers.install_info = () => ({ program: "Codex", publisher: "OpenAI", source: "https://example.test/kaynak" });
  answers.connect = () => connecting.promise;
  render(<App />);
  await click("ChatGPT ile bağlan");
  await screen.findByText("https://example.test/kaynak");
  screen.getByText("OpenAI");
  expect(called("connect")).toHaveLength(0);

  await click("Kur ve bağlan");
  expect(called("connect")).toEqual([{ provider: "chatgpt", how: "install" }]);
  const now = () => document.querySelector('[aria-current="step"]')?.textContent;
  await step({ step: "installing" });
  expect(now()).toBe("Program kuruluyor");
  await step({ step: "opening" });
  expect(now()).toBe("Giriş sayfası açılıyor");
  await step({ step: "waiting", page: true, code: false });
  expect(now()).toBe("Tarayıcıda onayla");
  expect(screen.queryByLabelText("Sayfa bir kod verdiyse")).toBeNull();
  await step({ step: "waiting", page: true, code: true });
  const code = screen.getByLabelText<HTMLInputElement>("Sayfa bir kod verdiyse");
  fireEvent.change(code, { target: { value: "deneme-kodu" } });
  await step({ step: "waiting", page: true, code: true });
  expect(code.value).toBe("deneme-kodu");
  await click("Kodu gönder");
  expect(called("send_connect_code")).toEqual([{ code: "deneme-kodu" }]);
  await click("Aç");
  expect(called("open_connect_page")).toHaveLength(1);

  await act(async () => connecting.resolve({ provider: "chatgpt", installed: true, signed_in: true, method: null }));
  await screen.findByRole("heading", { name: "Hangisi?" });
  await screen.findByText("ChatGPT bağlı");
});

test("bağlanma iptal edilince öteki sağlayıcıya hemen geçilir, eskisinin sonucu yenisini bozmaz", async () => {
  const first = later<MentorStatus>();
  answers.settings = () => ({ ...settings, setup_done: false });
  answers.mentor_status = () => noMentor.map((status) => ({ ...status, installed: true }));
  answers.connect = ({ provider }) => (provider === "claude" ? first.promise : new Promise(() => {}));
  render(<App />);
  await click("Claude ile bağlan");
  await click("İptal");
  expect(called("cancel")).toEqual([{ work: "connect" }]);
  await screen.findByText("Bağlanma iptal edildi.");
  await click("ChatGPT ile bağlan");
  await act(async () => first.reject({ code: "cancelled", message: "" }));
  screen.getByText("Giriş sayfası açılıyor", { selector: "li" });
  expect(called("connect")).toEqual([
    { provider: "claude", how: "installed" },
    { provider: "chatgpt", how: "installed" },
  ]);
});

test("ilan önizlenir, onaylanmadan kaydedilmez, tek ilanlı belge işe bağlanır", async () => {
  const draft = { company: "Deniz", role: "Geliştirici", from_posting: true, topics: ["sql"] };
  let read = 0;
  answers.read_jobs = () => {
    read += 1;
    if (read === 2) throw { code: "doc_no_text", message: "" };
    return { jobs: [draft], found_by: "words" };
  };
  answers.add_job = () => 7;
  answers.attach_document = () => 0;
  render(<App />);
  await goTo("İşler");
  const files = [new File(["ilan"], "şirket ilanı.pdf"), new File(["x"], "taranmış.pdf")];
  fireEvent.change(await screen.findByLabelText("Dosya seç"), { target: { files } });

  // Bir dosyanın hatası diğerini durdurmaz.
  await screen.findByText(/Dosyada seçilebilir metin yok/);
  const preview = screen.getByRole("region", { name: "Eklenecek işler" });
  expect(called("add_job")).toHaveLength(0);
  const upload = calls.find((call) => call.command === "read_jobs");
  expect(upload?.headers).toEqual({ name: encodeURIComponent("şirket ilanı.pdf") });
  expect(new TextDecoder().decode(upload?.args as Uint8Array)).toBe("ilan");

  fireEvent.change(within(preview).getByLabelText("Şirket"), { target: { value: "Deniz Banka" } });
  await click("1 işi ekle");
  await screen.findByText("şirket ilanı.pdf işe bağlandı.");
  expect(called("add_job")).toEqual([{ job: { ...draft, company: "Deniz Banka" } }]);
  expect(calls.find((call) => call.command === "attach_document")?.headers).toEqual({
    name: encodeURIComponent("şirket ilanı.pdf"),
    job: "7",
  });
});

test("egzersiz kurulur, tur ekrana gelir ve yanıtlar egzersizin kimliğiyle gider", async () => {
  answers.mentor_status = () => [claude];
  answers.start_session = ({ scope }) =>
    (scope as { mode: string }).mode === "exercise" ? [{ ...choice, id: "e1", q: "Egzersiz sorusu" }] : [choice];
  answers.create_exercise = () => ({ id: 42, title: "N+1", asked: 10, passed: 7, source: "mentor" });
  render(<App />);
  await screen.findByText("Claude bağlı");
  await click("Egzersiz oluştur");
  fireEvent.change(screen.getByLabelText("Ne çalışmak istiyorsun?"), { target: { value: " EF Core N+1 " } });
  fireEvent.click(screen.getByLabelText("10"));
  const [, level] = screen.getAllByRole("combobox", { name: "Seviye" });
  fireEvent.change(level!, { target: { value: "hard" } });
  await click("Oluştur");
  expect(called("create_exercise")).toEqual([{ text: "EF Core N+1", count: 10, level: "hard" }]);
  await screen.findByText("10 soru istendi, 7 tanesi denetimden geçti.");
  await screen.findByRole("heading", { name: "Egzersiz sorusu" });
  await pick("b", /armut/);
  press("Enter");
  await screen.findByText("Açıklama metni");
  expect(called("answer")).toMatchObject([{ id: "e1", exercise: 42 }]);
});

test("skor tablosu zayıftan başlar, başlıkla sıralanır, ölçülmeyen hep sonda kalır", async () => {
  const row = (id: string, name: string, score: number | null, answered: number): ScoreRow => ({
    id,
    name,
    score,
    state: "growing",
    level: "medium",
    answered,
    questions: answered,
    accuracy: null,
    overconfident: 0,
    last: null,
    change: null,
  });
  answers.score_board = () => ({
    ...board,
    answered: 20,
    topics: [row("csharp", "C#", 0.8, 5), row("docker", "Docker", null, 1), row("sql", "SQL", 0.3, 14)],
  });
  render(<App />);
  await goTo("Skor");
  const table = await screen.findByRole("table");
  const names = () => within(table).getAllByRole("rowheader").map((cell) => cell.textContent);
  expect(names()).toEqual(["SQL", "C#", "Docker"]);
  const header = within(table).getByRole("columnheader", { name: "Skor" });
  expect(header.getAttribute("aria-sort")).toBe("ascending");
  fireEvent.click(within(header).getByRole("button"));
  expect(names()).toEqual(["C#", "SQL", "Docker"]);
  expect(header.getAttribute("aria-sort")).toBe("descending");
  fireEvent.click(within(table).getByRole("button", { name: "Yanıt" }));
  expect(names()).toEqual(["Docker", "C#", "SQL"]);
});

test("vaka: mentor takip sorusu sorar, puanlar ve cevaptan alıntıyı gösterir", async () => {
  answers.mentor_status = () => [claude];
  answers.follow_up = ({ turns }) => ((turns as unknown[]).length === 1 ? "Peki ya zaman aşımı?" : null);
  answers.grade_case = () => result;
  render(<App />);
  await screen.findByText("Claude bağlı");
  await goTo("Vakalar");
  await click(/Çift ödeme/);
  // Ölçütler cevaptan önce görünmez.
  expect(screen.queryByText("Beklenen bir")).toBeNull();
  expect(button("Cevabı gönder")).toHaveProperty("disabled", true);
  fireEvent.change(screen.getByLabelText("Cevabın"), { target: { value: "İlk cevap" } });
  await click("Cevabı gönder");
  await screen.findByText("Peki ya zaman aşımı?");
  fireEvent.change(screen.getByLabelText("Cevabın"), { target: { value: "İkinci cevap" } });
  await click("Cevabı gönder");
  await screen.findByText("eksik söz");
  screen.getByText("Güçlü cevap metni");
  expect(called("grade_case")).toEqual([
    {
      id: "case-1",
      job: null,
      turns: [
        { asked: "Nasıl önlersin?", answer: "İlk cevap" },
        { asked: "Peki ya zaman aşımı?", answer: "İkinci cevap" },
      ],
    },
  ]);
});

test("vaka mentorsuz: bütün ölçütler puanlanmadan kaydedilmez", async () => {
  answers.save_case_result = () => ({ ...result, graded_by: null });
  render(<App />);
  await goTo("Vakalar");
  await click(/Çift ödeme/);
  fireEvent.change(await screen.findByLabelText("Cevabın"), { target: { value: "Cevap" } });
  await click("Cevabı gönder");
  const first = screen.getByRole("group", { name: "Birinci ölçüt puanı" });
  fireEvent.click(within(first).getByLabelText("3"));
  expect(button("Puanları kaydet")).toHaveProperty("disabled", true);
  fireEvent.click(within(screen.getByRole("group", { name: "İkinci ölçüt puanı" })).getByLabelText("1"));
  await click("Puanları kaydet");
  await screen.findByText("Kendin puanladın");
  expect(called("save_case_result")).toEqual([{ id: "case-1", job: null, points: [3, 1] }]);
  expect(called("follow_up")).toHaveLength(0);
});

/** Egzersiz isteğini hatayla düşürür; hata kutusu ekrana gelene kadar bekler. */
const failExercise = async (code: string, message = "") => {
  answers.create_exercise = () => Promise.reject({ code, message });
  render(<App />);
  await click(texts.tr.exercise.title);
  const box = await screen.findByLabelText<HTMLInputElement>(texts.tr.exercise.label);
  await screen.findByText("Claude bağlı");
  fireEvent.change(box, { target: { value: "Kafka" } });
  fireEvent.submit(box.closest("form")!);
  return { box, alert: await screen.findByRole("alert") };
};
const signedIn = (...providers: MentorStatus["provider"][]) =>
  noMentor.map((status) => ({ ...status, installed: true, signed_in: providers.includes(status.provider) }));

test.each(Object.keys(texts.tr.errors) as ErrorCode[])("hata açıklanır ve yazılan silinmez: %s", async (code) => {
  if (code === "cancelled") return; // Hata sayılmaz, kutusu yoktur.
  answers.mentor_status = () => signedIn("claude");
  const { box, alert } = await failExercise(code, "raw program text");
  within(alert).getByText(texts.tr.errors[code]);
  expect(box.value).toBe("Kafka");
  expect(within(alert).getAllByRole("button").length).toBeGreaterThan(0);
  // Programın İngilizce sözü ancak "Teknik ayrıntı" açılınca görünür.
  expect(within(alert).queryByText("raw program text")?.closest("details")?.open ?? false).toBe(false);
});

test("egzersizden önce ne harcayacağı yazar ve soru sayısıyla değişir", async () => {
  answers.mentor_status = () => signedIn("claude");
  render(<App />);
  await click(texts.tr.exercise.title);
  await screen.findByText(texts.tr.common.cost("35.000"));
  fireEvent.click(screen.getByRole("radio", { name: "10" }));
  await screen.findByText(texts.tr.common.cost("70.000"));
});

test("kullanım hakkı dolunca öteki mentora yalnızca kullanıcı isterse geçilir ve iş sürer", async () => {
  answers.mentor_status = () => signedIn("claude", "chatgpt");
  await failExercise("limit");
  expect(called("create_exercise")).toHaveLength(1);
  expect(called("save_settings")).toHaveLength(0);
  answers.create_exercise = () => ({ id: 0, title: "Kafka", asked: 5, passed: 0, source: "mentor" });
  await click("ChatGPT ile dene");
  await waitFor(() => expect(called("create_exercise")).toHaveLength(2));
  expect(called("save_settings")).toEqual([{ settings: { ...settings, mentor: "chatgpt" } }]);
  expect(called("connect")).toHaveLength(0);
});

test("oturum düşünce yeniden bağlanılır ve yarım iş kendiliğinden sürer", async () => {
  answers.mentor_status = () => signedIn("claude");
  await failExercise("signed_out");
  answers.connect = () => claude;
  answers.create_exercise = () => ({ id: 0, title: "Kafka", asked: 5, passed: 0, source: "mentor" });
  await click("Yeniden bağlan");
  await waitFor(() => expect(called("create_exercise")).toHaveLength(2));
  expect(called("connect")).toEqual([{ provider: "claude", how: "again" }]);
});

test("kayıt dosyası açılamazsa neden yazılır, yeniden deneyince uygulama açılır", async () => {
  answers.settings = () => Promise.reject({ code: "db_broken", message: "file is not a database" });
  render(<App />);
  await screen.findByText(systemTexts().errors.db_broken);
  answers.settings = () => settings;
  await click(systemTexts().common.retry);
  await screen.findByRole("heading", { name: "Hangisi?" });
});

test("bir ekran çökerse menü çalışmayı sürdürür", async () => {
  const quiet = vi.spyOn(console, "error").mockImplementation(() => {});
  answers.score_board = () => ({ ...board, topics: null });
  render(<App />);
  await goTo("Skor");
  await screen.findByText("Bu ekran açılamadı. Kayıtlı bilgilerin duruyor.");
  answers.score_board = () => board;
  await click("Yeniden aç");
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  await goTo("Bugün");
  await screen.findByRole("heading", { name: "Hangisi?" });
  quiet.mockRestore();
});

test("tema uygulanır ve dil değişince arayüz İngilizce olur", async () => {
  render(<App />);
  await goTo("Ayarlar");
  expect(document.documentElement.dataset.theme).toBe("dark");
  fireEvent.click(await screen.findByLabelText("English"));
  await screen.findByRole("heading", { name: "Settings" });
  expect(called("save_settings")).toEqual([{ settings: { ...settings, lang: "en" } }]);
});

test("arayüzün çağırdığı her komut Rust tarafında kayıtlıdır", () => {
  const api = readFileSync("src/api.ts", "utf8");
  const main = readFileSync("src-tauri/src/main.rs", "utf8");
  const names = [...api.matchAll(/(?:invoke|upload)<.*?>\("(\w+)"/g)].map((match) => match[1]);
  expect(names.length).toBeGreaterThan(10);
  for (const name of names) expect(main).toMatch(new RegExp(`(commands|voice)::${name},`));
});

const spent = { provider: "claude", work: "case", requests: 3, failed: 1, uncounted: 1, input: 1200, cached: 300, output: 45 };
const account = {
  signed_in: true,
  email: "biri@example.com",
  plan: "max",
  limits: [
    { minutes: 300, model: null, used_percent: 4, resets_at: null, resets_text: "7pm" },
    { minutes: 10080, model: "Opus", used_percent: 10, resets_at: 1_798_776_000, resets_text: null },
  ],
};

test("bağlı hesap üst satırdan açılır: kim, ne kaldı, ne harcandı", async () => {
  answers.mentor_status = () => [claude];
  answers.mentor_account = () => account;
  answers.mentor_usage = () => ({ today: [], week: [spent], total: [spent, { ...spent, provider: "chatgpt" }], since: 1 });
  render(<App />);
  await click("Claude bağlı");
  const dialog = await screen.findByRole("dialog", { name: "Hesap ve kullanım" });
  await within(dialog).findByText("biri@example.com, Max planı");
  within(dialog).getByText("%96 kaldı");
  within(dialog).getByText("Haftalık sınır (Opus)");
  within(dialog).getByText("Bu dönemde istek yok.");
  fireEvent.click(within(dialog).getByRole("radio", { name: "Toplam" }));
  // Öteki mentorun harcaması bu toplama karışmaz.
  within(dialog).getByRole("row", { name: "Toplam 3 1.200 300 45" });
  within(dialog).getByText("1 isteğin token sayısı bildirilmedi, toplama girmedi.");
  const [period] = called("mentor_usage") as { today: number; week: number }[];
  expect(new Date(period!.today * 1000).getHours()).toBe(0);
  expect(new Date(period!.week * 1000).getHours()).toBe(0);
});

test("bilgi gelmezse uydurulmaz, resmî sayfa açılabilir", async () => {
  answers.mentor_status = () => [claude];
  answers.mentor_account = () => ({ signed_in: true, email: null, plan: null, limits: [] });
  answers.mentor_usage = () => ({ today: [], week: [], total: [], since: null });
  render(<App />);
  await goTo("Ayarlar");
  await screen.findByText("Hesap adı alınamadı");
  screen.getByText("Claude kalan miktarı bildirmiyor.");
  await click("Claude kullanım sayfasını aç");
  expect(called("open_usage_page")).toEqual([{ provider: "claude" }]);
});

test("çıkış önce sorar, vazgeçilebilir, hata olursa hesap bağlı kalır", async () => {
  answers.mentor_status = () => [claude];
  answers.mentor_account = () => account;
  answers.mentor_usage = () => ({ today: [], week: [], total: [], since: null });
  answers.mentor_busy = () => true;
  let works = false;
  answers.sign_out = () => {
    if (!works) throw { code: "sign_out_failed", message: "keychain is locked" };
    return { ...claude, signed_in: false };
  };
  render(<App />);
  await click("Claude bağlı");
  await click("Claude hesabından çıkış yap");
  await screen.findByText(/Mentor şu an bir iş yapıyor.*Claude Code programının oturumu da kapanır/);
  await click("Vazgeç");
  expect(called("sign_out")).toHaveLength(0);

  await click("Claude hesabından çıkış yap");
  await click("Çıkış yap");
  await screen.findByText(/hesabın hâlâ bağlı/);
  works = true;
  await click("Claude hesabından çıkış yap");
  await click("Çıkış yap");
  await screen.findByRole("button", { name: "Mentor bağla" });
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("Claude'un yazıyla verdiği yenilenme zamanı okunur", () => {
  const now = new Date(2026, 11, 27, 20, 0);
  const read = (text: string) => readReset(text, now)?.getTime();
  expect(read("9:30pm")).toBe(new Date(2026, 11, 27, 21, 30).getTime());
  expect(read("7am")).toBe(new Date(2026, 11, 28, 7).getTime());
  expect(read("Jan 1 at 12am")).toBe(new Date(2027, 0, 1).getTime());
  expect(read("Jan 1, 2027 at 7am")).toBe(new Date(2027, 0, 1, 7).getTime());
  expect(readReset("soon", now)).toBeNull();
});

test("seviye Bugün'de seçilir, kaydedilir ve tur yeniden gelir", async () => {
  render(<App />);
  const pick = await screen.findByRole("combobox", { name: "Seviye" });
  expect(pick).toHaveProperty("value", "auto");
  await screen.findByText(/SQL, soru 1 \/ 3, kolay seviye/);
  const before = called("start_session").length;
  fireEvent.change(pick, { target: { value: "hard" } });
  await waitFor(() => expect(called("start_session")).toHaveLength(before + 1));
  expect(called("save_settings")).toEqual([{ settings: { ...settings, level: "hard" } }]);
  // Egzersiz kutusu da aynı seviyeyle açılır.
  await click("Egzersiz oluştur");
  const [, exercise] = screen.getAllByRole("combobox", { name: "Seviye" });
  expect(exercise).toHaveProperty("value", "hard");
});

test("seviyede soru kalmadıysa söylenir ve mentora yazdırma önerilir", async () => {
  answers.mentor_status = () => [claude];
  answers.start_session = () => [{ ...choice, reason: "new", wanted: "hard" }];
  render(<App />);
  await screen.findByText(/yeni zor soru kalmadı/);
  await click("Mentora zor soru yazdır");
  expect(screen.getByRole("textbox", { name: /Ne çalışmak istiyorsun/ })).toHaveProperty("value", "SQL");
  await click("Oluştur");
  expect(called("create_exercise")).toEqual([{ text: "SQL", count: 5, level: "hard" }]);
});

test("mentor yoksa yazdırma düğmesi çıkmaz; tekrar, seviyeden bağımsız geldiğini söyler", async () => {
  answers.start_session = () => [
    { ...choice, level: "hard", wanted: null, last: { at: Date.now() / 1000 - 86_400, outcome: "wrong" } },
    { ...order, reason: "new", level: null, wanted: "easy" },
  ];
  render(<App />);
  await screen.findByText(/dün yanlış yanıtlamıştın. Tekrarlar seçtiğin seviyeye bakmaz/);
  await pick("A", /elma/);
  press("Enter");
  await click("Sonraki");
  await screen.findByText(/seviyesi belirsiz/);
  screen.getByText(/yeni kolay soru kalmadı/);
  expect(screen.queryByRole("button", { name: /Mentora kolay/ })).toBeNull();
});

test("konuya özel seviye Konular'da seçilir, o konunun turunda da görünür", async () => {
  render(<App />);
  await goTo("Konular");
  const pick = await screen.findByRole("combobox", { name: "SQL: Seviye" });
  expect(pick).toHaveProperty("value", "");
  answers.overview = () => ({ ...overview, topics: [{ ...overview.topics[0]!, own_level: "medium" }] });
  fireEvent.change(pick, { target: { value: "medium" } });
  await waitFor(() => expect(called("set_topic_level")).toEqual([{ topic: "sql", level: "medium" }]));
  await waitFor(() => expect(pick).toHaveProperty("value", "medium"));
  await click("SQL: Çalış");
  const own = await screen.findByRole("combobox", { name: "Seviye" });
  expect(own).toHaveProperty("value", "medium");
  fireEvent.change(own, { target: { value: "easy" } });
  await waitFor(() => expect(called("set_topic_level")).toContainEqual({ topic: "sql", level: "easy" }));
  expect(called("save_settings")).toHaveLength(0);
});

test("yanıttan sonra kendi yanlışın en üstte, harfler ekrandakiyle aynı", async () => {
  const four = { ...choice, options: ["elma", "armut", "kiraz", "ayva"] };
  answers.start_session = () => [four];
  answers.answer = () => ({
    ...feedback,
    wrong: ["elma", "ayva", "kiraz"].map((t) => ({ t, why: `${t} gerekçesi` })),
  });
  render(<App />);
  await pick("C", /kiraz/);
  press("Enter");
  const heading = await screen.findByRole("heading", { name: "Diğerleri neden değil?" });
  const rows = within(heading.parentElement!).getAllByRole("listitem");
  expect(rows.map((row) => row.textContent)).toEqual([
    "CkirazSenin seçiminkiraz gerekçesi",
    "Aelmaelma gerekçesi",
    "Dayvaayva gerekçesi",
  ]);
  screen.getByText("Doğru cevap: B) armut");
});

test("mentorun yanıtı paragraf, madde ve kod olarak görünür, HTML çalışmaz", async () => {
  answers.mentor_status = () => [claude];
  answers.ask_mentor = () => ({
    author: "Claude",
    answer: "Önce `await` kullan.\n\n- bir\n- **iki**\n\n```csharp\nvar x = 1;\n```\n<img src=x onerror=alert(1)>",
    video: null,
  });
  render(<App />);
  await pick("A", /elma/);
  press("Enter");
  await click("Mentora sor");
  fireEvent.change(screen.getByRole("textbox", { name: "Mentora sor" }), { target: { value: "neden?" } });
  await click("Gönder");
  const code = await screen.findByText("var x = 1;");
  const reply = code.parentElement!;
  expect(code.tagName).toBe("PRE");
  expect(within(reply).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["bir", "iki"]);
  expect(within(reply).getByText("await").tagName).toBe("CODE");
  within(reply).getByText("<img src=x onerror=alert(1)>");
  expect(reply.querySelector("img")).toBeNull();
});

test("yeni soru kalmadıysa tur sonunda söylenir; yazdırma o konu için istenir, soru gelince tur açılır", async () => {
  answers.mentor_status = () => [claude];
  answers.overview = () => ({ ...overview, due: 3, mistakes: 4 });
  render(<App />);
  await screen.findByText("Claude bağlı");
  answers.start_session = () => [];
  await goTo("Konular");
  await click("SQL: Çalış");
  await screen.findByRole("heading", { name: "Bu konuda yeni soru kalmadı" });
  expect(screen.queryByRole("button", { name: "Bir tur daha" })).toBeNull();
  await click("Mentora yeni soru yazdır");
  expect(called("write_questions")).toEqual([{ topics: ["sql"] }]);
  await act(async () => void (await emit("writing", { state: "started" })));
  expect(button("Mentora yeni soru yazdır")).toHaveProperty("disabled", true);
  // Hata olursa "Yeniden dene" de aynı konuyu ister.
  await act(async () => void (await emit("writing", { state: "failed", code: "offline", message: "" })));
  await click("Yeniden dene");
  expect(called("write_questions")).toEqual([{ topics: ["sql"] }, { topics: ["sql"] }]);
  await act(async () => void (await emit("writing", { state: "done", count: 5 })));
  await click("Bir tur daha");
  expect(called("start_session").at(-1)).toEqual({ scope: { mode: "topics", ids: ["sql"] } });
  // O haber eskidi: yine boş gelirse yine söylenir.
  await screen.findByRole("heading", { name: "Bu konuda yeni soru kalmadı" });

  await click("Yanlışlarımı yeniden çöz (4)");
  expect(called("start_session").at(-1)).toEqual({ scope: { mode: "mistakes" } });
  await screen.findByRole("heading", { name: "Yanlışların" });
  await click("Zamanı gelen tekrarları çöz (3)");
  expect(called("start_session").at(-1)).toEqual({ scope: { mode: "due" } });
});

test("dolu turun sonunda bir tur daha açılır, gösterilen soru bildirilir", async () => {
  const seven = Array.from({ length: 7 }, (_, index) => ({ ...recall, id: `r${index}` }));
  answers.start_session = () => seven;
  render(<App />);
  for (const [index] of seven.entries()) {
    await click("Beklenen noktaları göster");
    await click("Kaydet");
    await click(index === 6 ? "Turu bitir" : "Sonraki");
  }
  await screen.findByRole("button", { name: "Bir tur daha" });
  expect(screen.queryByText(/yeni soru kalmadı/)).toBeNull();
  expect(called("question_shown")).toEqual(seven.map(({ id }) => ({ id })));
});

test("tekrar zamanı gelen fikir başka soruyla gelince bunu söyler", async () => {
  answers.start_session = () => [{ ...choice, related: { at: Date.now() / 1000 - 86_400, outcome: "wrong" } }];
  render(<App />);
  await screen.findByText("Aynı fikri ölçen bir soruyu dün yanlış yanıtlamıştın, bu kez farklı bir soruyla geldi.");
});

test("arka planda yazma Ayarlar'da kapatılır; bugünkü sayı ve bekleme nedeni görünür", async () => {
  answers.refill = () => ({ added: 7, batches: 1, max: 2, hold: "limit", error: null });
  render(<App />);
  await goTo("Ayarlar");
  await screen.findByText("Bugün 7 yeni soru eklendi. Arka planda 1 / 2 parti kullanıldı.");
  screen.getByText(/hakkın azaldığı için şimdilik beklemede/);
  const group = screen.getByRole("group", { name: /arka planda yazılsın/ });
  fireEvent.click(within(group).getByLabelText("Kapalı"));
  await waitFor(() => expect(called("save_settings")).toEqual([{ settings: { ...settings, refill: false } }]));
  await waitFor(() => expect(screen.queryByText(/şimdilik beklemede/)).toBeNull());
});

const work = { id: 5, company: "Örnek A.Ş.", role: "Dev", from_posting: true, topics: ["sql"], documents: [{ id: 1, name: "ilan.txt", bytes: 900 }], score: null, measured: 0 };
const fact = (text: string, date: string | null) => ({ text, url: "https://www.ornek.example/hakkinda", date });
const company: Company = {
  name: "Örnek A.Ş.",
  at: 1_700_000_000,
  author: "Claude",
  lang: "tr",
  found: "employer",
  about: [fact("Ödeme altyapısı sunar.", null)],
  products: [],
  technologies: [fact("C# kullanır.", "2026-11")],
  news: [],
  reasons: [],
};

test("şirket araştırılır; her bilgi kaynağıyla, bulunamayan yazıyla görünür", async () => {
  let stored: Company | null = null;
  answers.overview = () => ({ ...overview, jobs: [{ ...work, status: "Test bekleniyor" }] });
  answers.mentor_status = () => [claude];
  answers.company = () => ({ skip: null, company: stored, stale: stored !== null });
  answers.research_company = () => ((stored = company), null);
  render(<App />);
  await goTo("İşler");
  await screen.findByText("Başvuru durumu: Test bekleniyor");
  await click("Şirketi araştır");
  await screen.findByText(/Ödeme altyapısı sunar/);
  expect(called("research_company")).toEqual([{ job: 5 }]);
  expect(screen.getAllByRole("link", { name: "ornek.example" })).toHaveLength(2);
  screen.getByText(/, Kasım 2026/);
  expect(screen.getAllByText("Bulunamadı")).toHaveLength(3);
  screen.getByText(/Bir aydan eski, değişmiş olabilir/);
  button("Yenile");
});

test("adı belli olmayan ya da aracı olan işveren hakkında bilgi gösterilmez", async () => {
  answers.overview = () => ({ ...overview, jobs: [work] });
  answers.company = () => ({ skip: "hidden", company: null, stale: false });
  render(<App />);
  await goTo("İşler");
  await screen.findByText("İlan şirketin adını vermiyor, bu yüzden araştırılamaz.");
  expect(screen.queryByRole("button", { name: "Şirketi araştır" })).toBeNull();
  cleanup();
  answers.company = () => ({ skip: null, company: { ...company, found: "agency" }, stale: false });
  render(<App />);
  await goTo("İşler");
  await screen.findByText(/işe alım firmasına ait/);
  expect(screen.queryByText("Ne yapıyor")).toBeNull();
});

const rehearsal: Rehearsal = {
  id: 3,
  at: 1_700_000_000,
  setup: { job: 5, lang: "en", format: "written", kind: "technical", minutes: 10 },
  company: "Örnek A.Ş.",
  role: "Dev",
  step: { at: "ask", asked: "How do you read a query plan?", follow_up: false, number: 1, total: 2 },
  spent: 0,
  replies: [],
  score: null,
  report: null,
  topics: ["sql", null],
  repeated: [],
};
const reply = { question: 0, asked: "How do you read a query plan?", follow_up: false, text: "I look the scans.", seconds: 4, speech: null };
const reviewed: Rehearsal = {
  ...rehearsal,
  step: { at: "done" },
  replies: [reply, { ...reply, question: 1, asked: "Why us?", text: "" }],
  score: 0.5,
  report: {
    author: "Claude",
    at: 1_700_000_100,
    summary: "Clear start.",
    reviews: [
      {
        question: 0,
        points: 2,
        good: "You started with the scans.",
        missing: "Row estimates.",
        strong: "I start with [your example].",
        fixes: [{ said: "I look the scans", better: "I look at the scans", why: "Look needs at." }],
      },
    ],
  },
};

test("prova: seçimler gider, cevaptan sonra takip sorusu gelir, bitince rapor okunur", async () => {
  const deciding: Rehearsal = { ...rehearsal, step: { at: "deciding" }, replies: [reply] };
  answers.overview = () => ({ ...overview, jobs: [work] });
  answers.mentor_status = () => [claude];
  answers.start_rehearsal = () => rehearsal;
  answers.answer_rehearsal = ({ text }) =>
    text === "" ? { ...deciding, step: { at: "done" }, replies: [reply, { ...reply, follow_up: true, text: "" }] } : deciding;
  answers.follow_up_rehearsal = () => ({
    ...deciding,
    step: { at: "ask", asked: "Which scan worries you?", follow_up: true, number: 1, total: 2 },
  });
  answers.grade_rehearsal = () => reviewed;
  answers.repeat_rehearsal_question = () => ({ ...reviewed, repeated: [0] });
  render(<App />);
  await screen.findByText("Claude bağlı");
  await goTo("Prova");
  await screen.findByText(/yazı olarak Claude hesabına gider/);
  fireEvent.click(screen.getByLabelText("Teknik"));
  fireEvent.click(screen.getByLabelText("İngilizce"));
  fireEvent.click(screen.getByLabelText("20 dakika"));
  await click("Provaya başla");
  expect(called("start_rehearsal")).toEqual([
    { setup: { job: 5, lang: "en", format: "written", kind: "technical", minutes: 20 } },
  ]);
  const question = await screen.findByRole("heading", { name: "How do you read a query plan?" });
  expect(question.getAttribute("lang")).toBe("en");

  // Başka ekrana bakınca yazılan cevap durur.
  fireEvent.change(screen.getByLabelText("Cevabın"), { target: { value: " I look the scans. " } });
  await goTo("Konular");
  await goTo("Prova");
  await click("Cevabı gönder");
  await screen.findByRole("heading", { name: "Which scan worries you?" });
  screen.getByText("Takip sorusu");
  expect(called("answer_rehearsal")).toMatchObject([{ id: 3, text: "I look the scans.", heard: null }]);
  expect(called("follow_up_rehearsal")).toEqual([{ id: 3, skip: false }]);

  await click("Soruyu geç");
  await screen.findByText("Clear start.");
  screen.getByText(/Claude değerlendirdi, 2 \/ 4/);
  screen.getByText("Köşeli parantezleri kendi deneyiminle doldur.");
  screen.getByText("I look at the scans");
  screen.getByText("Bu soruyu geçtin.");
  await click("Tekrara ekle");
  await screen.findByText("Tekrara eklendi, yarın sorulur");
  expect(called("repeat_rehearsal_question")).toEqual([{ id: 3, question: 0 }]);
  await click("Bu konudan çalış: SQL");
  expect(called("start_session").at(-1)).toEqual({ scope: { mode: "topics", ids: ["sql"] } });
});

test("kötü soru değişir; mentor yazamazsa soru ve yazılan cevap durur", async () => {
  answers.rehearsals = () => [rehearsal];
  let fails = true;
  answers.replace_rehearsal_question = () => {
    if (fails) throw { code: "offline", message: "" };
    return { ...rehearsal, step: { ...rehearsal.step, asked: "The index was dropped by mistake. What now?" } };
  };
  render(<App />);
  await goTo("Prova");
  await click("Örnek A.Ş., Dev: Sürdür");
  fireEvent.change(await screen.findByLabelText("Cevabın"), { target: { value: "yarım cevap" } });
  await click("Bu soru kötü");
  await click("Çok kolay");
  await waitFor(() => expect(called("replace_rehearsal_question")).toEqual([{ id: 3, why: "easy" }]));
  expect(await screen.findByLabelText("Cevabın")).toHaveProperty("value", "yarım cevap");
  fails = false;
  await click("Bu soru kötü");
  await click("İşle ilgisiz");
  await screen.findByRole("heading", { name: "The index was dropped by mistake. What now?" });
  expect(screen.getByLabelText("Cevabın")).toHaveProperty("value", "");
});

test("ilan metni yoksa prova baştan söyler; metin yapıştırılır ya da yine de başlanır", async () => {
  let documents: unknown[] = [];
  answers.overview = () => ({ ...overview, jobs: [{ ...work, documents }] });
  answers.mentor_status = () => [claude];
  answers.attach_document = () => {
    documents = work.documents;
    return 1;
  };
  answers.settings = () => ({ ...settings, profile_offered: false });
  render(<App />);
  await screen.findByText("Claude bağlı");
  await goTo("Prova");
  await screen.findByText("Bu işin ilan metni yok, sorular genel kalır.");
  expect(button("Yine de başla")).toHaveProperty("disabled", false);
  await click("Şimdi değil");
  await waitFor(() => expect(called("save_settings")).toMatchObject([{ settings: { profile_offered: true } }]));

  const box = within(screen.getByText(/sorular genel kalır/).closest("div")!).getByRole("textbox");
  fireEvent.change(box, { target: { value: "SQL bilen geliştirici arıyoruz." } });
  await click("İlanı bu işe ekle");
  await screen.findByRole("button", { name: "Provaya başla" });
  expect(screen.queryByText(/sorular genel kalır/)).toBeNull();
});

test("ses seçilir, dinlenir ve sesli okuma kapatılır", async () => {
  const reading = later<void>();
  answers.voices = ({ lang }) =>
    lang === "tr"
      ? [
          { id: "a", name: "Yelda", lang: "tr-TR", natural: true, female: true },
          { id: "b", name: "Cem", lang: "tr-TR", natural: false, female: false },
        ]
      : [];
  answers.speak = () => reading.promise;
  answers.hush = () => undefined;
  render(<App />);
  await goTo("Ayarlar");
  await click("Türkçe ses: Sesi dinle");
  await screen.findByRole("button", { name: "Türkçe ses: Okumayı durdur" });
  expect(called("speak")).toMatchObject([{ lang: "tr", voice: "a", pace: "normal" }]);
  await act(async () => reading.resolve());
  await screen.findByRole("button", { name: "Türkçe ses: Sesi dinle" });
  fireEvent.change(screen.getByLabelText("Türkçe ses"), { target: { value: "b" } });
  await waitFor(() => expect(called("save_settings").at(-1)).toMatchObject({ settings: { voice_tr: "b" } }));
  fireEvent.click(screen.getByLabelText("Yavaş"));
  await waitFor(() => expect(called("save_settings").at(-1)).toMatchObject({ settings: { voice_pace: "slow" } }));
  fireEvent.click(screen.getByLabelText("Sesli okuma kapalı"));
  await waitFor(() => expect(called("save_settings").at(-1)).toMatchObject({ settings: { read_aloud: false } }));
});

test("doğal ses yalnızca düğmeyle iner, lisansı önce okunur, bozulursa söylenir", async () => {
  const natural = { supported: true, bytes: 400 * 1024 * 1024, have: 0, ready: false, license: "BigScience Open RAIL-M" };
  const download = later<unknown>();
  answers.natural_voice = () => ({ ...natural });
  answers.voices = () =>
    natural.ready ? [{ id: "supertonic:F1", name: "Supertonic F1", lang: "tr", natural: true, female: true }] : [];
  answers.download_natural = () => download.promise;
  render(<App />);
  await goTo("Ayarlar");
  await screen.findByText(/^400 MB/);
  expect(screen.getByText("BigScience Open RAIL-M")).toBeDefined();
  expect(called("download_natural")).toEqual([]);
  await click("Doğal sesi indir");
  await screen.findByText("İniyor, %0");
  natural.have = 100 * 1024 * 1024;
  await act(async () => download.reject({ code: "natural_broken", message: "" }));
  await screen.findByText(/İnen ses dosyası bozuk çıktı/);
  expect(called("save_settings")).toEqual([]);

  answers.download_natural = () => Object.assign(natural, { ready: true, have: natural.bytes });
  await click("İndirmeyi sürdür");
  await screen.findByLabelText("Türkçe ses");
  expect(called("save_settings").at(-1)).toMatchObject({ settings: { voice_tr: "", voice_en: "" } });

  // Doğal ses okuyamazsa sistemin sesi okur ve bu söylenir.
  answers.speak = () => "voice_engine";
  answers.hush = () => undefined;
  await click("Türkçe ses: Sesi dinle");
  await screen.findByText(/Doğal ses okuyamadı/);
});

test("yarım prova sürer; mentor hata verince takip sorusu olmadan geçilir", async () => {
  answers.rehearsals = () => [{ ...rehearsal, step: { at: "deciding" }, replies: [reply] }];
  answers.follow_up_rehearsal = ({ skip }) => {
    if (!skip) throw { code: "limit", message: "" };
    return { ...rehearsal, step: { at: "ask", asked: "Why us?", follow_up: false, number: 2, total: 2 }, replies: [reply] };
  };
  render(<App />);
  await goTo("Prova");
  await click("Örnek A.Ş., Dev: Sürdür");
  await click("Takip sorusu olmadan sür");
  await screen.findByRole("heading", { name: "Why us?" });
  expect(called("follow_up_rehearsal")).toEqual([
    { id: 3, skip: false },
    { id: 3, skip: true },
  ]);
  await click("Prova listesine dön");
  await click("Örnek A.Ş., Dev: Provayı sil");
  expect(called("remove_rehearsal")).toHaveLength(0);
  await click("Provayı sil");
  expect(called("remove_rehearsal")).toEqual([{ id: 3 }]);
});

test("hak dolunca ne zaman açılacağı yazar, öteki mentora tek düğmeyle geçilir", async () => {
  const at = Math.floor(Date.now() / 1000) + 60;
  let full = true;
  answers.overview = () => ({ ...overview, jobs: [work] });
  answers.mentor_status = () => [claude, { ...claude, provider: "chatgpt" }];
  answers.mentor_account = () => ({
    ...account,
    limits: [
      { minutes: 300, model: null, used_percent: 100, resets_at: at, resets_text: null },
      { minutes: 10080, model: null, used_percent: 30, resets_at: at + 999_999, resets_text: null },
    ],
  });
  answers.start_rehearsal = () => {
    if (full) throw { code: "limit", message: "" };
    return rehearsal;
  };
  render(<App />);
  await screen.findByText("Claude bağlı");
  await goTo("Prova");
  await click("Provaya başla");
  const clock = new Intl.DateTimeFormat("tr-TR", { timeStyle: "short" }).format(new Date(at * 1000));
  await screen.findByText(new RegExp(`yenilenme zamanı: .*${clock}`));
  // Kendiliğinden geçilmez.
  expect(called("save_settings")).toHaveLength(0);
  full = false;
  await click("ChatGPT ile dene");
  await screen.findByRole("heading", { name: "How do you read a query plan?" });
  expect(called("save_settings")).toMatchObject([{ settings: { mentor: "chatgpt" } }]);
});

/** Sahte mikrofon, kamera ve okuyan ses. Gerçek aygıt hiçbir testte açılmaz. */
function fakeDevices({ voices = ["tr-TR", "en-US"], deny = "" }: { voices?: string[]; deny?: "" | "audio" | "video" } = {}) {
  const spoken: { text: string; lang: string }[] = [];
  const tracks: { kind: string; readyState: string; stop: () => void }[] = [];
  let listener: { port: { onmessage?: (event: { data: Float32Array }) => void } } | undefined;
  class Stream {
    constructor(public tracks: { kind: string }[]) {}
    getTracks = () => this.tracks;
    getAudioTracks = () => this.tracks.filter((track) => track.kind === "audio");
    getVideoTracks = () => this.tracks.filter((track) => track.kind === "video");
  }
  vi.stubGlobal("MediaStream", Stream);
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: {
      getUserMedia: async (wish: { audio?: unknown; video?: unknown }) => {
        const kind = wish.audio ? "audio" : "video";
        if (deny === kind) throw new DOMException("", "NotAllowedError");
        const track = { kind, readyState: "live", stop: () => void (track.readyState = "ended") };
        tracks.push(track);
        return new Stream([track]);
      },
    },
  });
  vi.stubGlobal(
    "AudioContext",
    class {
      state = "running";
      audioWorklet = { addModule: async () => {} };
      createMediaStreamSource = () => ({ connect: () => {} });
      resume = async () => {};
      suspend = async () => {};
      close = async () => void (this.state = "closed");
    },
  );
  vi.stubGlobal(
    "AudioWorkletNode",
    class {
      port = {};
      constructor() {
        listener = this;
      }
    },
  );
  vi.stubGlobal(
    "MediaRecorder",
    class {
      static isTypeSupported = (type: string) => type === "video/mp4";
      state = "recording";
      mimeType = "video/mp4";
      ondataavailable?: (event: { data: Blob }) => void;
      onstop?: () => void;
      start = () => {};
      stop = () => {
        this.state = "inactive";
        this.ondataavailable?.({ data: new Blob(["film"]) });
        this.onstop?.();
      };
    },
  );
  vi.stubGlobal(
    "SpeechSynthesisUtterance",
    class {
      lang = "";
      constructor(public text: string) {}
    },
  );
  vi.stubGlobal("speechSynthesis", {
    getVoices: () => [{ lang: "en-US", localService: false }, ...voices.map((lang) => ({ lang, localService: true }))],
    speak: (words: { text: string; lang: string }) => spoken.push({ text: words.text, lang: words.lang }),
    cancel: () => {},
    addEventListener: (_: string, done: () => void) => done(),
  });
  URL.createObjectURL = () => "blob:film";
  URL.revokeObjectURL = () => {};
  return {
    spoken,
    live: () => tracks.filter((track) => track.readyState === "live").map((track) => track.kind),
    hear: (seconds: number) => listener?.port.onmessage?.({ data: new Float32Array(16_000 * seconds).fill(0.5) }),
  };
}
afterEach(() => vi.unstubAllGlobals());

test("sesli prova: soru okunur, konuşma yazıya çevrilir, düzeltilen metin gider, mikrofon kapanır", async () => {
  const devices = fakeDevices();
  const voiced: Rehearsal = { ...rehearsal, setup: { ...rehearsal.setup, format: "voice" } };
  answers.overview = () => ({ ...overview, jobs: [work] });
  answers.mentor_status = () => [claude];
  answers.start_rehearsal = () => voiced;
  answers.transcribe = () => "Um, I look the scans.";
  answers.answer_rehearsal = () => ({ ...voiced, step: { at: "deciding" }, replies: [reply] });
  answers.follow_up_rehearsal = () => later().promise;
  render(<App />);
  await screen.findByText("Claude bağlı");
  await goTo("Prova");
  fireEvent.click(await screen.findByLabelText("Sesli"));
  await click("Provaya başla");
  await screen.findByRole("heading", { name: "How do you read a query plan?" });
  await waitFor(() => expect(devices.spoken).toEqual([{ text: "How do you read a query plan?", lang: "en-US" }]));
  expect(devices.live()).toEqual([]);

  await click("Cevaplamaya başla");
  await screen.findByText("Mikrofon açık, kayıt sürüyor");
  expect(devices.live()).toEqual(["audio"]);
  devices.hear(12);
  await click("Cevabı bitir");
  const box = await screen.findByLabelText("Cevabın");
  expect(box).toHaveProperty("value", "Um, I look the scans.");
  expect(devices.live()).toEqual([]);
  const sent = calls.find((call) => call.command === "transcribe")!;
  expect((sent.args as Uint8Array).length).toBe(12 * 16_000 * 2);
  expect(sent.headers).toEqual({ lang: "en" });

  // Düzeltilen metin gider; ölçü için söylenen de yanında durur.
  fireEvent.change(box, { target: { value: "I look at the scans." } });
  await click("Cevabı gönder");
  await waitFor(() =>
    expect(called("answer_rehearsal")).toMatchObject([
      { text: "I look at the scans.", heard: { text: "Um, I look the scans.", seconds: 12 } },
    ]),
  );
});

test("mikrofon izni yoksa ya da ses kurulu değilse yazarak sürer", async () => {
  fakeDevices({ voices: ["tr-TR"], deny: "audio" });
  answers.rehearsals = () => [{ ...rehearsal, setup: { ...rehearsal.setup, format: "voice" } }];
  render(<App />);
  await goTo("Prova");
  await click("Örnek A.Ş., Dev: Sürdür");
  // İnternete metin yollayan ses varken bile kullanılmaz.
  await screen.findByText(/İngilizce okuyan bir ses yok/);
  await click("Cevaplamaya başla");
  await screen.findByText(/Mikrofon izni verilmedi/);
  await click("Yazarak cevapla");
  screen.getByLabelText("Cevabın");
});

test("kayıt sürerken başka ekrana geçilince mikrofon kapanır", async () => {
  const devices = fakeDevices();
  answers.rehearsals = () => [{ ...rehearsal, setup: { ...rehearsal.setup, format: "voice" } }];
  answers.transcribe = () => "I start with";
  render(<App />);
  await goTo("Prova");
  await click("Örnek A.Ş., Dev: Sürdür");
  await click("Cevaplamaya başla");
  await screen.findByText("Mikrofon açık, kayıt sürüyor");
  await goTo("Konular");
  await waitFor(() => expect(devices.live()).toEqual([]));
  await goTo("Prova");
  expect(await screen.findByLabelText("Cevabın")).toHaveProperty("value", "I start with");
});

test("görüntülü prova: kayıt bellekte kalır, Sakla denince yazılır, silinince gider", async () => {
  const devices = fakeDevices();
  const filmed: Rehearsal = { ...rehearsal, setup: { ...rehearsal.setup, format: "video" } };
  answers.rehearsals = () => [filmed];
  answers.transcribe = () => "I look the scans.";
  answers.answer_rehearsal = () => ({ ...filmed, step: { at: "done" }, replies: [reply] });
  answers.grade_rehearsal = () => ({ ...reviewed, setup: filmed.setup });
  answers.keep_recording = () => "2026-12-29 14.05 1.mp4";
  render(<App />);
  await goTo("Prova");
  await click("Örnek A.Ş., Dev: Sürdür");
  await screen.findByLabelText("Kendi görüntün");
  expect(devices.live()).toEqual(["video"]);
  await click("Cevaplamaya başla");
  await screen.findByText("Mikrofon ve kamera açık, kayıt sürüyor");
  devices.hear(1);
  await click("Cevabı bitir");
  await click("Cevabı gönder");
  await screen.findByRole("heading", { name: "Kayıtların" });
  await screen.findByText("Clear start.");
  await waitFor(() => expect(devices.live()).toEqual([]));
  expect(called("keep_recording")).toHaveLength(0);

  await click("Sakla");
  await screen.findByText(/TUTOD içinde: 2026-12-29 14.05 1.mp4/);
  const kept = calls.find((call) => call.command === "keep_recording")!;
  expect(kept.headers).toMatchObject({ kind: "mp4" });
  await click("Listeden kaldır");
  expect(screen.queryByRole("heading", { name: "Kayıtların" })).toBeNull();
});

test("dosya yoksa prova başlamadan indirilir; yarım kalan sürer", async () => {
  let files: VoiceFile[] = [{ ...ready, have: 100 * 1024 * 1024, ready: false }, small];
  const work_ = later<VoiceFile[]>();
  answers.overview = () => ({ ...overview, jobs: [work] });
  answers.mentor_status = () => [claude];
  answers.voice_files = () => files;
  answers.download_voice = () => work_.promise;
  render(<App />);
  await screen.findByText("Claude bağlı");
  await goTo("Prova");
  expect(await screen.findByRole("button", { name: "Provaya başla" })).toHaveProperty("disabled", false);
  fireEvent.click(screen.getByLabelText("Sesli"));
  expect(button("Provaya başla")).toHaveProperty("disabled", true);
  const setup = screen.getByText(/bir dosya gerekiyor/).parentElement!;
  within(setup).getByText("100 MB indi, yarım kaldı");
  fireEvent.click(within(setup).getByRole("button", { name: "Büyük: İndirmeyi sürdür" }));
  await act(async () => void (await emit("voice", { size: "large", have: 287_020_598 })));
  await within(setup).findByText("İniyor, %50");
  files = [ready, small];
  await act(async () => work_.resolve(files));
  await waitFor(() => expect(button("Provaya başla")).toHaveProperty("disabled", false));
});

test("alçak pencerede bant grup başına bir konu gösterir, kalanı Konular'a götürür", async () => {
  answers.overview = () => ({ ...overview, topics: [topic("sql", "SQL", 0.3), topic("redis", "Redis", 0.2), topic("csharp", "C#", 0.8)] });
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query.includes("max-height"),
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  try {
    render(<App />);
    const band = await screen.findByRole("region", { name: "Konular" });
    expect(within(band).getByRole("button", { name: /^SQL:/ })).toBeDefined();
    expect(within(band).queryByRole("button", { name: /^Redis:/ })).toBeNull();
    fireEvent.click(within(band).getByRole("button", { name: "1 daha" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Konular" })).toBeDefined();
    expect(screen.getByRole("button", { name: /^Redis:/ })).toBeDefined();
  } finally {
    vi.unstubAllGlobals();
  }
});

const noExam = { id: "exam:rag", questions: 2, passed: false, started: false, last: null };
const ragModule: CourseModule = {
  id: "rag",
  title: "RAG",
  goal: "Kaynaklı yanıt.",
  state: "unmeasured",
  lessons: [
    { id: "a", title: "İlk ders", minutes: 3, done: false, started: false },
    { id: "b", title: "İkinci ders", minutes: 4, done: false, started: false },
  ],
  exam: noExam,
  lab: { task: "Kur", done: ["Çalıştı"], fault: "Boz" },
  lab_done: false,
  sources: [{ title: "Kaynak", url: "https://example.com/" }],
};
const course: CoursePath = {
  id: "ai-engineer",
  title: "AI Engineer",
  goal: "Ürün kur.",
  modules: [ragModule],
  exam: { ...noExam, id: "final:ai-engineer" },
};
const ask = (id: string, q: string): CourseQuestion => ({ id, module: "RAG", q, code: null, options: ["evet", "hayır"] });
const lessonA: Lesson = {
  id: "a",
  title: "İlk ders",
  module: "RAG",
  slides: [
    {
      title: "Akış",
      visual: { kind: "flow", rows: [[{ id: "x", t: "Soru", s: null }, { id: "y", t: "Yanıt", s: null }]], back: null },
      say: [
        { t: "Önce `soru` gelir.", on: "x" },
        { t: "Sonra yanıt.", on: "y" },
      ],
    },
    { title: "Son", visual: { kind: "layers", items: [{ id: "k", t: "Katman", s: null }] }, say: [{ t: "Bitti.", on: null }] },
  ],
  recall: null,
  check: ask("check:a", "Ne yaparsın?"),
};
const verdict = (id: string, correct: boolean): Verdict => ({
  id,
  q: id,
  picked: correct ? "evet" : "hayır",
  correct,
  answer: "evet",
  why: correct ? null : "Çünkü hayır değil.",
  explain: "Gerekçe metni",
});
const project = {
  id: "ajan",
  path: "ai-engineer",
  title: "Destek ajanı",
  brief: "Kur ve yayına al.",
  steps: ["Aracı yaz."],
  done: ["Beş kişi kullandı."],
  show: "Çizim.",
};
const career: Career = {
  stages: [{ id: "temel", title: "Temel", goal: "Ortak dil.", modules: ["rag"], projects: [project] }],
  roles: [
    {
      path: "ai-engineer",
      title: "AI Engineer",
      short: "Ürün yapar.",
      question: "Çalışıyor mu?",
      about: "Yazılımcıdır.",
      owns: ["Arama"],
      makes: ["Özellik"],
      leaves: ["Model eğitimi"],
      judged: "Kullanım.",
      trap: "Ölçmemek.",
      scene: "Taslak yazar.",
    },
  ],
  phases: [{ title: "Kurmak", work: [{ title: "Arama yazmak", parts: ["leads"], module: "rag", note: "Günlük işi." }] }],
  others: [],
  sources: [],
  projects_done: [],
  certificates: [
    {
      id: "ai-engineer",
      needs: [
        { kind: "module", id: "rag", done: true },
        { kind: "project", id: "ajan", done: false },
      ],
      earned: null,
    },
  ],
};
const courseAnswers = () => {
  answers.courses = () => [course];
  answers.career = () => career;
  answers.lesson = () => lessonA;
  answers.answer_course = () => verdict("check:a", false);
};

test("ders: anlatılan yer işaretlenir, ses adım adım okur, soru yanıtlanınca ders biter", async () => {
  courseAnswers();
  const reading = [later<null>(), later<null>()];
  let spoke = 0;
  answers.voices = () => [{ id: "v", name: "Ses", lang: "tr-TR", natural: true, female: null }];
  answers.speak = () => reading[spoke++]?.promise ?? new Promise(() => {});
  render(<App />);
  await goTo("Eğitimler");
  await click("Sıradaki ders: İlk ders");
  await screen.findByRole("heading", { name: "Akış" });
  const marked = () => document.querySelector(".stage [data-on]")?.textContent;
  expect(marked()).toBe("Soru");

  await click("Dinle");
  await waitFor(() => expect(called("speak")).toMatchObject([{ text: "Önce soru gelir.", lang: "tr" }]));
  await act(async () => reading[0]!.resolve(null));
  expect(marked()).toBe("Yanıt");
  await waitFor(() => expect(called("speak")).toHaveLength(2));

  // Başka ekrana geçince susar, dönünce yeri durur ve kendiliğinden okumaz.
  await goTo("Skor");
  await waitFor(() => expect(called("hush")).toHaveLength(1));
  await goTo("Eğitimler");
  expect(marked()).toBe("Yanıt");
  button("Dinle");

  press("ArrowRight");
  await screen.findByRole("heading", { name: "Son" });
  expect(called("save_course_place").at(-1)).toEqual({ id: "lesson:a", place: '{"at":"slide","slide":1,"step":0}' });
  press("ArrowRight");
  await screen.findByRole("heading", { name: "Ne yaparsın?" });
  await pick("b", /hayır/);
  press("Enter");
  await screen.findByText("Çünkü hayır değil.");
  expect(called("answer_course")).toEqual([{ id: "check:a", picked: "hayır" }]);
  expect(called("finish_lesson")).toEqual([{ id: "a" }]);
  button("Sonraki ders: İkinci ders");
});

test("yarım kalan ders kaldığı yerden sürer; Türkçe ses yoksa söylenir", async () => {
  courseAnswers();
  const started = { ...ragModule, lessons: ragModule.lessons.map((one) => ({ ...one, started: one.id === "a" })) };
  answers.courses = () => [{ ...course, modules: [started] }];
  answers.course_place = () => '{"at":"slide","slide":0,"step":1}';
  render(<App />);
  await goTo("Eğitimler");
  await click("Kaldığın yerden sür: İlk ders");
  await screen.findByRole("heading", { name: "Akış" });
  expect(document.querySelector(".stage [data-on]")?.textContent).toBe("Yanıt");
  await click("Dinle");
  await screen.findByText(/Türkçe bir ses yok/);
  button("Dinle");
  await click("Ara ver");
  await screen.findByRole("heading", { level: 1, name: "Eğitimler" });
});

test("sınav: doğrular en sonda açılır, ara verilince yanıtlar durur, mentora yazdırma yalnızca kutuyu doldurur", async () => {
  courseAnswers();
  answers.mentor_status = () => [claude];
  answers.course_exam = () => [ask("exam:rag:0", "Birinci?"), ask("exam:rag:1", "İkinci?")];
  answers.grade_course_exam = () => ({
    correct: 1,
    total: 2,
    passed: false,
    items: [verdict("exam:rag:0", true), verdict("exam:rag:1", false)],
  });
  let saved: string | null = null;
  answers.course_place = () => saved;
  answers.save_course_place = ({ place }) => void (saved = place as string);
  render(<App />);
  await goTo("Eğitimler");
  await click("Sınava gir");
  await screen.findByRole("heading", { name: "Birinci?" });
  await pick("a", /evet/);
  await click("Ara ver");
  await click("Sınava gir");
  await screen.findByRole("heading", { name: "İkinci?" });
  expect(screen.queryByText("Gerekçe metni")).toBeNull();
  await pick("b", /hayır/);
  await click("Sınavı bitir");
  await screen.findByRole("heading", { name: "2 sorudan 1 doğru" });
  expect(called("grade_course_exam")).toEqual([
    { id: "exam:rag", answers: [["exam:rag:0", "evet"], ["exam:rag:1", "hayır"]] },
  ]);
  screen.getByText("Çünkü hayır değil.");

  await click("Modüllere dön");
  await click("Mentora test yazdır");
  // Aynı kutu Bugün'de de açılır; oradaki gizli.
  const boxes = await screen.findAllByLabelText<HTMLTextAreaElement>("Ne çalışmak istiyorsun?");
  expect(boxes.at(-1)!.value).toMatch(/^RAG\. Hedef: Kaynaklı yanıt\./);
  expect(called("create_exercise")).toHaveLength(0);
});

test("sıra seviyelere ayrılır: sınavlar bitince proje sıraya gelir ve yapıldığı kaydedilir", async () => {
  courseAnswers();
  const passed = { ...ragModule, exam: { ...noExam, passed: true } };
  answers.courses = () => [{ ...course, modules: [passed], exam: { ...noExam, id: "final:ai-engineer", passed: true } }];
  render(<App />);
  await goTo("Eğitimler");
  await screen.findByRole("heading", { name: "1. seviye: Temel" });
  await click("Sıradaki proje: Destek ajanı");
  await screen.findByText("AI Engineer sertifikası bu projeyi ister.");
  fireEvent.click(screen.getByLabelText("Hepsini yaptım"));
  await waitFor(() => expect(called("mark_project")).toEqual([{ id: "ajan", done: true }]));
});

test("meslekler: iş açılınca kimin yaptığı ve dersi görünür, ders oradan açılır", async () => {
  courseAnswers();
  render(<App />);
  await goTo("Eğitimler");
  await click("Meslekler");
  await click("Arama yazmak");
  await screen.findByText("Günlük işi.");
  await click(/^Bunu öğreten modül/);
  await screen.findByRole("heading", { name: ragModule.title });
});

test("sertifika: alınmadan örnek görünür ve yazdırılmaz, ad kaydedilir, alınınca yazdırılır", async () => {
  courseAnswers();
  render(<App />);
  await goTo("Eğitimler");
  await click("Sertifikalar");
  await screen.findByText("2 koşulun 1 tanesi tamam");
  const field = screen.getByLabelText("Sertifikada yazacak ad");
  fireEvent.change(field, { target: { value: "Deneme Kişi" } });
  fireEvent.blur(field);
  await click("Örneğini gör");
  await screen.findByText("Henüz alınmadı");
  await screen.findByText(/geçince alınır/);
  expect(screen.queryByRole("button", { name: "Yazdır ya da PDF kaydet" })).toBeNull();
  await waitFor(() => expect(called("save_settings").at(-1)).toMatchObject({ settings: { certificate_name: "Deneme Kişi" } }));

  cleanup();
  answers.career = () => ({ ...career, certificates: [{ ...career.certificates[0]!, earned: 1_800_000_000 }] });
  answers.settings = () => ({ ...settings, certificate_name: "Deneme Kişi" });
  render(<App />);
  await goTo("Eğitimler");
  await click("Sertifikalar");
  await click("Sertifikayı aç");
  await screen.findByText("Deneme Kişi");
  await screen.findByText("AI Engineer eğitimi");
  await screen.findByText("Uygulama projesi (kendi beyanı)");
  await screen.findByText(/resmî ya da akredite değildir/);
  await click("Yazdır ya da PDF kaydet");
  await waitFor(() => expect(called("print_certificate")).toHaveLength(1));
});
