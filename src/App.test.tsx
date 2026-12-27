/**
 * Arayüzü gerçek bileşenlerle çalıştırır; yalnızca Rust tarafı taklit edilir.
 * `mockIPC`, `invoke` çağrılarını yakalar; komut adları ve argümanlar böylece denetlenir.
 */
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Feedback, Overview, Question, Settings } from "./api";
import { App } from "./App";

const settings: Settings = { lang: "tr", theme: "dark", mentor: "auto", profile: "" };
const overview: Overview = {
  due: 2,
  answered: 9,
  streak: 2,
  recent_days: [true, true, false, false, false, false, false],
  topics: [{ id: "sql", name: "SQL", score: 0.3, seen: 4, total: 6, jobs: 5 }],
  traps: [],
  jobs: [],
};
const base = { topic: "SQL", reason: "due", code: null, author: null } as const;
const questions: Question[] = [
  { ...base, id: "q1", q: "Hangisi?", kind: "choice", options: ["elma", "armut"] },
  { ...base, id: "q2", q: "Sırala", kind: "order", options: ["iki", "bir"] },
  { ...base, id: "q3", q: "Anlat", kind: "recall", options: ["nokta 1", "nokta 2"], author: "Claude" },
];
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

let calls: { command: string; args: unknown }[];

beforeEach(() => {
  calls = [];
  window.scrollTo = vi.fn() as typeof window.scrollTo;
  mockWindows("main");
  mockIPC(
    (command, args) => {
      calls.push({ command, args });
      if (command === "settings") return settings;
      if (command === "overview") return overview;
      if (command === "start_session") return questions;
      if (command === "answer") return feedback;
      if (command === "ask_mentor") throw { code: "no_mentor", message: "" };
      if (command === "mentor_status") return [];
      return null;
    },
    { shouldMockEvents: true },
  );
});
afterEach(cleanup);

const press = (key: string) => fireEvent.keyDown(document.body, { key });
const called = (command: string) => calls.filter((call) => call.command === command).map((call) => call.args);

test("tur baştan sona yürür ve yanıtlar doğru biçimde gönderilir", async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Başla" }));

  // Çoktan seçmeli, klavyeyle: A, sonra Enter (eminim).
  await screen.findByRole("heading", { name: "Hangisi?" });
  press("Enter");
  expect(called("answer")).toHaveLength(0);
  press("a");
  press("Enter");
  await screen.findByText("Yanlış, üstelik emindin");
  screen.getByText("Çünkü elma değil.");
  screen.getByText("Yarım gün sonra yeniden sorulacak.");
  fireEvent.click(screen.getByRole("button", { name: "Sonraki" }));

  // Sıralama, tıklayarak; T: tahmin.
  fireEvent.click(await screen.findByRole("button", { name: /bir/ }));
  fireEvent.click(screen.getByRole("button", { name: /iki/ }));
  press("t");
  await screen.findByText("Doğru sıra");
  fireEvent.click(screen.getByRole("button", { name: "Sonraki" }));

  // Açık uçlu.
  fireEvent.click(await screen.findByRole("button", { name: "Beklenen noktaları göster" }));
  fireEvent.click(screen.getByLabelText("nokta 2"));
  fireEvent.click(screen.getByRole("button", { name: "Kaydet" }));
  await screen.findByText("Açıklama metni");

  expect(called("answer")).toEqual([
    { id: "q1", answer: { kind: "choice", text: "elma" }, confident: true },
    { id: "q2", answer: { kind: "order", steps: ["bir", "iki"] }, confident: false },
    { id: "q3", answer: { kind: "recall", covered: 1 }, confident: true },
  ]);

  fireEvent.click(screen.getByRole("button", { name: "Turu bitir" }));
  await screen.findByRole("heading", { name: "3 sorudan 0 doğru" });
});

test("mentor sorusu kaldırılınca özetten de düşer", async () => {
  questions.splice(0, 2);
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Başla" }));
  fireEvent.click(await screen.findByRole("button", { name: "Beklenen noktaları göster" }));
  fireEvent.click(screen.getByRole("button", { name: "Kaydet" }));
  fireEvent.click(await screen.findByRole("button", { name: "Soru hatalı, kaldır" }));
  await screen.findByText("Soru kaldırıldı ve sonucu silindi.");
  fireEvent.click(screen.getByRole("button", { name: "Turu bitir" }));
  await screen.findByRole("heading", { name: "0 sorudan 0 doğru" });
});

test("tema uygulanır ve dil değişince arayüz İngilizce olur", async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Ayarlar" }));
  expect(document.documentElement.dataset.theme).toBe("dark");
  fireEvent.click(screen.getByLabelText("English"));
  await screen.findByRole("heading", { name: "Settings" });
  expect(called("save_settings")).toEqual([{ settings: { ...settings, lang: "en" } }]);
});

test("arayüzün çağırdığı her komut Rust tarafında kayıtlıdır", () => {
  const api = readFileSync("src/api.ts", "utf8");
  const main = readFileSync("src-tauri/src/main.rs", "utf8");
  const names = [...api.matchAll(/invoke<.*?>\("(\w+)"/g)].map((match) => match[1]);
  expect(names.length).toBeGreaterThan(10);
  for (const name of names) expect(main).toContain(`commands::${name},`);
});
