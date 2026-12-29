/** Kendi kameran: görüntülü prova sürerken açık, başka ekrana geçince ve prova bitince kapalı. */
import { useCallback, useEffect, useState } from "react";
import type { Failure } from "../api";
import { closeStream, mediaFailure, openCamera } from "./recorder";

export type Camera = { stream: MediaStream | null; failure: Failure | undefined; retry: () => void };

export function useCamera(on: boolean): Camera {
  const [stream, setStream] = useState<MediaStream | null>(null);
  const [failure, setFailure] = useState<Failure>();
  const [turn, setTurn] = useState(0);
  useEffect(() => {
    if (!on) return;
    let gone = false;
    let mine: MediaStream | undefined;
    setFailure(undefined);
    openCamera().then(
      (opened) => {
        // İzin geç verildi ve ekran değiştiyse kamera açık kalmasın.
        if (gone) return closeStream(opened);
        mine = opened;
        setStream(opened);
      },
      (error) => !gone && setFailure(mediaFailure(error, true)),
    );
    return () => {
      gone = true;
      if (mine) closeStream(mine);
      setStream(null);
    };
  }, [on, turn]);
  return { stream, failure, retry: useCallback(() => setTurn((now) => now + 1), []) };
}
