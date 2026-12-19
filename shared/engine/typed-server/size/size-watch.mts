import type { Reservation } from './reservation.mts';

export type Measure = (pid: number) => number | undefined;

export type SizeWatch = {
  readonly pid: number | undefined;
  readonly reservation: Reservation;
  readonly measure: Measure;
  readonly everyMs: number;
  readonly heldByCalls: () => number;
};

/** Resizes `reservation` to the measured size of the process tree every `everyMs`; returns what stops it. */
export function watchSize({
  pid,
  reservation,
  measure,
  everyMs,
  heldByCalls,
}: SizeWatch): () => void {
  if (pid === undefined) {
    return () => {
      reservation.release();
    };
  }
  const timer = setInterval(() => {
    reservation.resize(measure(pid), heldByCalls());
  }, everyMs);
  timer.unref();
  return () => {
    clearInterval(timer);
    reservation.release();
  };
}
