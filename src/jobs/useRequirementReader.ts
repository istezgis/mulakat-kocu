import { useCallback, useRef, useState } from "react";
import { api, type Failure, toFailure } from "../api";

/** Mentorun şart okuması. İşler ekranında tutulur: okurken başka işe bakılabilir. */
export function useRequirementReader(onChange: () => Promise<void>) {
  const [reading, setReading] = useState<number>();
  const [failed, setFailed] = useState<{ job: number; failure: Failure }>();
  const busy = useRef(false);

  const read = useCallback(
    async (job: number) => {
      if (busy.current) return;
      busy.current = true;
      setReading(job);
      setFailed(undefined);
      try {
        await api.readRequirements(job);
        await onChange();
      } catch (error) {
        setFailed({ job, failure: toFailure(error) });
      } finally {
        busy.current = false;
        setReading(undefined);
      }
    },
    [onChange],
  );
  return { reading, failed, read, cancel: () => void api.cancel("requirements") };
}

export type RequirementReader = ReturnType<typeof useRequirementReader>;
