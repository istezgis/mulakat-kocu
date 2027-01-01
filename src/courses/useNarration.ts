/**
 * Dersi bilgisayarın sesiyle, adım adım okur. Adım okununca `onDone` çağrılır ve ders ilerler;
 * `playing` açıkken başka adıma geçilirse okuma oradan sürer. Metin hiçbir servise gönderilmez.
 */
import { useEffect, useRef, useState } from "react";
import type { Lang, Settings } from "../api";
import { type Speaker, speakerFor, voiceOf } from "../rehearsal/reading";

/** Dersler şimdilik yalnızca Türkçe. */
const LANG: Lang = "tr";

/** Kod ve vurgu işaretleri okunmaz. */
const spoken = (text: string) => text.replace(/[`*]/g, "");

/** `key`: okunan adımın kimliği; aynı metin iki adımda geçse de yeniden okunur. */
export function useNarration(text: string | undefined, key: string, playing: boolean, settings: Settings, onDone: (ok: boolean) => void) {
  const [silent, setSilent] = useState(false);
  const speaker = useRef<Promise<Speaker | undefined>>(undefined);
  /** Süren durdurma. Yeni okuma bunu bekler, yoksa geç gelen "sus" yenisini keser. */
  const stopping = useRef<Promise<void>>(Promise.resolve());
  const latest = useRef(onDone);
  latest.current = onDone;
  const voice = voiceOf(settings, LANG);
  const pace = settings.voice_pace;

  useEffect(() => {
    speaker.current = undefined;
  }, [voice, pace]);

  useEffect(() => {
    if (!playing || text === undefined) return;
    let over = false;
    let speaking: Speaker | undefined;
    const read = async () => {
      speaker.current ??= speakerFor(LANG, voice, pace);
      const found = await speaker.current;
      await stopping.current;
      if (over) return;
      setSilent(!found);
      if (!found) {
        // Ses sonradan indirilebilir; bir dahaki basışta yeniden aranır.
        speaker.current = undefined;
        over = true;
        latest.current(false);
        return;
      }
      speaking = found;
      const ok = await found.speak(spoken(text)).then(() => true, () => false);
      if (over) return;
      over = true;
      latest.current(ok);
    };
    void read();
    return () => {
      if (!over && speaking) stopping.current = speaking.stop();
      over = true;
    };
  }, [playing, text, key, voice, pace]);

  return silent;
}
