import { useCallback, useRef, useState } from "react";
import { api, type Failure, toFailure } from "../api";

/** Şirket araştırması. İşler ekranında tutulur: sürerken başka işe bakılabilir. */
export function useCompanyFinder() {
  const [finding, setFinding] = useState<number>();
  const [failed, setFailed] = useState<{ job: number; failure: Failure }>();
  /** Biten araştırma sayısı; açık sayfa bununla kendini tazeler. */
  const [done, setDone] = useState(0);
  const busy = useRef(false);

  const find = useCallback(async (job: number) => {
    if (busy.current) return;
    busy.current = true;
    setFinding(job);
    setFailed(undefined);
    try {
      await api.researchCompany(job);
      setDone((count) => count + 1);
    } catch (error) {
      setFailed({ job, failure: toFailure(error) });
    } finally {
      busy.current = false;
      setFinding(undefined);
    }
  }, []);
  return { finding, failed, done, find, cancel: () => void api.cancel("company") };
}

export type CompanyFinder = ReturnType<typeof useCompanyFinder>;
