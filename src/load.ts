/** Ekran açılınca veri yükleme: yükleniyor, geldi ve hata durumları tek yerde. */
import { useCallback, useEffect, useRef, useState } from "react";
import { type Failure, toFailure } from "./api";

export type Loaded<T> = { data: T | undefined; failure: Failure | undefined; reload: () => Promise<void> };

/** `key` değişince yeniden yükler. Eski veri yenisi gelene kadar ekranda kalır, sayfa titremez. */
export function useLoad<T>(load: () => Promise<T>, key: unknown = 0): Loaded<T> {
  const [data, setData] = useState<T>();
  const [failure, setFailure] = useState<Failure>();
  const latest = useRef(load);
  latest.current = load;
  // Geç gelen eski yanıt yenisinin üstüne yazmasın diye istekler numaralanır.
  const turn = useRef(0);

  const reload = useCallback(async () => {
    const mine = ++turn.current;
    try {
      const next = await latest.current();
      if (mine !== turn.current) return;
      setData(next);
      setFailure(undefined);
    } catch (error) {
      if (mine === turn.current) setFailure(toFailure(error));
    }
  }, []);

  useEffect(() => void reload(), [reload, key]);
  return { data, failure, reload };
}
