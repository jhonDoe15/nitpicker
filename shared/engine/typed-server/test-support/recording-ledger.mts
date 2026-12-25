import type { Semaphore } from '../../../processes/memory/memory-lease.mts';

export type RecordingLedger = Semaphore & { readonly events: string[] };

/** A ledger that grants every ask at once and records each lease and release, with its weight when asked to. */
export function recordingLedger({ weighedReleases = false } = {}): RecordingLedger {
  const events: string[] = [];
  return {
    events,
    acquire: (weight) => {
      events.push(`lease ${String(weight)}`);
      return Promise.resolve(() => {
        events.push(weighedReleases ? `release ${String(weight)}` : 'release');
      });
    },
  };
}
