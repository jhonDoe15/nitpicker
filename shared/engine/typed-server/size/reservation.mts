import {
  type Release,
  type Semaphore,
  pendingLease,
} from '../../../processes/memory/memory-lease.mts';

export type Bounds = { readonly floor: number; readonly cap: number };

export type Reservation = {
  readonly resize: (measured: number | undefined, heldByCalls: number) => void;
  readonly release: () => void;
};

const RESIZE_STEP_MEGABYTES = 256;

function target({ floor, cap }: Bounds, measured: number | undefined, heldByCalls: number): number {
  const wanted = measured === undefined ? floor : measured - heldByCalls;
  const stepped = Math.ceil(wanted / RESIZE_STEP_MEGABYTES) * RESIZE_STEP_MEGABYTES;
  return Math.max(floor, Math.min(cap, stepped));
}

/**
 * Leases `floor` from `memory` at once, then follows the size it is told: the measured size less what the running
 * calls already lease, between `floor` and `cap`. It grows by asking for the difference and shrinks by giving
 * back its latest asks, so what it already holds is never let go while a larger ask waits.
 */
export function sizedReservation(memory: Semaphore, bounds: Bounds): Reservation {
  const floor = Math.min(bounds.floor, bounds.cap);
  const base = pendingLease(memory, floor);
  const steps: { readonly megabytes: number; readonly release: Release }[] = [];
  let extra = 0;
  let ended = false;
  return {
    resize(measured, heldByCalls) {
      const wanted = target({ floor, cap: bounds.cap }, measured, heldByCalls) - floor;
      if (ended) {
        return;
      }
      for (const step of [...steps].reverse()) {
        if (extra > wanted) {
          steps.pop();
          extra -= step.megabytes;
          step.release();
        }
      }
      if (wanted > extra) {
        steps.push({ megabytes: wanted - extra, release: pendingLease(memory, wanted - extra) });
        extra = wanted;
      }
    },
    release() {
      if (!ended) {
        ended = true;
        for (const step of steps.splice(0).reverse()) {
          step.release();
        }
        base();
      }
    },
  };
}
