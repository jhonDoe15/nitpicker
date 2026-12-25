export const WRITES_PER_RUN = 400;
export const PAUSE_MS = 1000;
const RATE_LIMITED = /rate limit|abuse detection|submitted too quickly|HTTP 429/iu;

export type Writes = {
  readonly send: (write: () => void) => boolean;
  readonly stopReason: () => string;
};

export function pacedWrites(pause: (milliseconds: number) => void): Writes {
  let sent = 0;
  let refusal = '';
  return {
    send: (write) => {
      if (refusal !== '' || sent >= WRITES_PER_RUN) {
        return false;
      }
      if (sent > 0) {
        pause(PAUSE_MS);
      }
      sent += 1;
      try {
        write();
      } catch (error) {
        if (!RATE_LIMITED.test(String(error))) {
          throw error;
        }
        refusal = `GitHub refused a write over a rate limit: ${String(error)}`;
        return false;
      }
      return true;
    },
    stopReason: () => refusal || `a run writes at most ${String(WRITES_PER_RUN)} times`,
  };
}
