import { main } from './fixed-on-integration.mts';
import { localHistory } from './history/history.mts';

main(process.argv.slice(2), process.env, {
  out: process.stdout,
  err: process.stderr,
  history: () => localHistory(),
  pause: (milliseconds) => {
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, milliseconds);
  },
});
