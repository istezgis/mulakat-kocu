/** Masadaki tur. Uygulama açılınca günlük tur kendiliğinden gelir; soru istemek hiçbir şey kaydetmez. */
import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Failure, type Question, type Scope, toFailure } from "../api";

export type Round = {
  /** Her turda değişir; React böylece eski turun durumunu taşımaz. */
  key: number;
  scope: Scope;
  /** Konunun, işin ya da egzersizin adı. */
  name: string | undefined;
  /** Boşsa sorular daha gelmedi. */
  questions: Question[] | undefined;
  failure?: Failure;
};

export function useRound() {
  const [round, setRound] = useState<Round>({ key: 0, scope: { mode: "daily" }, name: undefined, questions: undefined });
  const turn = useRef(0);
  const touched = useRef(false);

  const start = useCallback(async (scope: Scope, name?: string) => {
    const key = ++turn.current;
    touched.current = false;
    // Arka arkaya iki tur istenirse yalnızca sonuncusu masaya gelir.
    const show = (part: Partial<Round>) =>
      key === turn.current && setRound({ key, scope, name, questions: undefined, ...part });
    show({});
    try {
      show({ questions: await api.startSession(scope) });
    } catch (error) {
      show({ failure: toFailure(error) });
    }
  }, []);

  useEffect(() => void start({ mode: "daily" }), [start]);
  return { round, start, touched };
}

export type RoundControl = ReturnType<typeof useRound>;
