/** Soruyu bilgisayarın kendi sesiyle okur. Metin hiçbir servise gönderilmez. */
import { useCallback, useEffect, useState } from "react";
import type { Lang } from "../api";

/** Ses listesi sayfa açıldıktan kısa süre sonra dolar; bu kadar beklenir. */
const WAIT = 2000;

/** `silent`: bu dilde bir ses kurulu değil. */
export type Reading = { state: "waiting" | "reading" | "idle" | "silent"; read: () => void; stop: () => void };

async function voiceFor(lang: Lang): Promise<SpeechSynthesisVoice | undefined> {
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

/** `on` iken soru gelir gelmez okunur; başka ekrana geçilince susar. */
export function useReading(text: string, lang: Lang, on: boolean): Reading {
  const [state, setState] = useState<Reading["state"]>("waiting");
  const [voice, setVoice] = useState<SpeechSynthesisVoice>();

  const stop = useCallback(() => {
    window.speechSynthesis?.cancel();
    setState((now) => (now === "reading" ? "idle" : now));
  }, []);
  const say = useCallback(
    (voice: SpeechSynthesisVoice) => {
      const words = new SpeechSynthesisUtterance(text);
      words.voice = voice;
      words.lang = voice.lang;
      words.onend = words.onerror = () => setState("idle");
      window.speechSynthesis.cancel();
      window.speechSynthesis.speak(words);
      setState("reading");
    },
    [text],
  );

  useEffect(() => {
    if (!on) return;
    let gone = false;
    void voiceFor(lang).then((found) => {
      if (gone) return;
      setVoice(found);
      if (found) say(found);
      else setState("silent");
    });
    return () => {
      gone = true;
      stop();
    };
  }, [on, lang, say, stop]);

  return { state, read: () => voice && say(voice), stop };
}
