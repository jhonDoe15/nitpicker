import { checkoutModuleUrl } from '../../paths/checkout-module.mts';
import { GIT_TIMEOUT_MS } from '../../processes/deadlines.mts';
import { workerBridge } from '../../processes/workers/worker-bridge.mts';

const WORKER = checkoutModuleUrl(new URL('./listing-worker.mjs', import.meta.url));

type StartedListings = {
  readonly start: (top: string) => void;
  readonly settle: (top: string) => void;
};

function startedListings(): StartedListings {
  const waits = new Map<string, () => void>();
  return {
    start: (top) => {
      const bridge = workerBridge(WORKER);
      const settled = bridge.begin({ top }, GIT_TIMEOUT_MS);
      waits.set(top, () => {
        settled();
        bridge.stop();
      });
    },
    settle: (top) => {
      const wait = waits.get(top);
      waits.delete(top);
      wait?.();
    },
  };
}

/**
 * `start` lists the repository at `top` in a worker, which stores the listing for the run. `settle` waits for it. Without
 * a started listing, or when it failed, the caller lists the repository itself.
 */
export const listingsAhead = startedListings();
