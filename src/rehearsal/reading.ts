/**
 * Soruyu bilgisayarın kendi sesiyle okur. Metin hiçbir servise gönderilmez.
 *
 * Mac'te okumayı Rust yapar: pencerenin tarayıcısı sonradan indirilen gelişmiş sesleri göstermeyebilir.
 * Öteki sistemlerde ses listesi boş gelir ve tarayıcının sesi kullanılır.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Lang, type Pace, type Settings } from "../api";

/** Ses listesi sayfa açıldıktan kısa süre sonra dolar; bu kadar beklenir. */
const WAIT = 2000;
/** Rust'taki `Pace::factor` ile aynı. */
const RATES: Record<Pace, number> = { slow: 0.85, normal: 1, fast: 1.2 };

/** `silent`: bu dilde bir ses kurulu değil. */
export type Reading = { state: "waiting" | "reading" | "idle" | "silent"; read: () => void; stop: () => void };

/** Okuma bitince çözülen söz veren okuyucu. */
export type Speaker = { speak: (text: string) => Promise<unknown>; stop: () => Promise<void> };

export const voiceOf = (settings: Settings, lang: Lang) => (lang === "tr" ? settings.voice_tr : settings.voice_en);

/** Boş seçim, indirilmişse doğal ses demektir. */
export const isNatural = (voice: string) => voice === "" || voice.startsWith("supertonic:");

/** Bu dilde okuyacak ses yoksa boş döner. */
export async function speakerFor(lang: Lang, voice: string, pace: Pace): Promise<Speaker | undefined> {
  const native = await api.voices(lang).catch(() => []);
  if (native.length > 0) {
    return { speak: (text) => api.speak(text, lang, voice, pace), stop: () => api.hush().catch(() => {}) };
  }
  const browser = await browserVoice(lang);
  if (!browser) return undefined;
  return {
    speak: (text) =>
      new Promise<void>((done) => {
        const words = new SpeechSynthesisUtterance(text);
        words.voice = browser;
        words.lang = browser.lang;
        words.rate = RATES[pace];
        words.onend = words.onerror = () => done();
        window.speechSynthesis.cancel();
        window.speechSynthesis.speak(words);
      }),
    stop: async () => window.speechSynthesis.cancel(),
  };
}

async function browserVoice(lang: Lang): Promise<SpeechSynthesisVoice | undefined> {
  const synth = window.speechSynthesis as SpeechSynthesis | undefined;
  if (!synth) return undefined;
  if (synth.getVoices().length === 0) {
    await new Promise<void>((done) => {
      const timer = setTimeout(done, WAIT);
      synth.addEventListener("voiceschanged", () => (clearTimeout(timer), done()), { once: true });
    });
  }
  // `localService`: bazı sesler metni internete yollar, onlar kullanılmaz.
  const mine = synth.getVoices().filter((voice) => voice.localService && voice.lang.toLowerCase().startsWith(lang));
  return mine.find((voice) => voice.default) ?? mine[0];
}

/** `on` iken okunabilir, kapanınca susar. `aloud`: soru gelir gelmez kendiliğinden okunur. */
export function useReading(text: string, lang: Lang, voice: string, pace: Pace, on: boolean, aloud: boolean): Reading {
  const [state, setState] = useState<Reading["state"]>("waiting");
  const speaker = useRef<Speaker>(undefined);
  /** Kaçıncı okuma; durdurulan okumanın geç gelen bitişi yenisini bitmiş göstermesin. */
  const turn = useRef(0);

  const stop = useCallback(() => {
    turn.current++;
    void speaker.current?.stop();
    setState((now) => (now === "reading" ? "idle" : now));
  }, []);
  const read = useCallback(() => {
    if (!speaker.current) return;
    const mine = ++turn.current;
    const done = () => turn.current === mine && setState("idle");
    setState("reading");
    speaker.current.speak(text).then(done, done);
  }, [text]);

  useEffect(() => {
    if (!on) return;
    let gone = false;
    void speakerFor(lang, voice, pace).then((found) => {
      if (gone) return;
      speaker.current = found;
      if (!found) setState("silent");
      else if (aloud) read();
      else setState("idle");
    });
    return () => {
      gone = true;
      stop();
    };
  }, [on, aloud, lang, voice, pace, read, stop]);

  return { state, read, stop };
}
