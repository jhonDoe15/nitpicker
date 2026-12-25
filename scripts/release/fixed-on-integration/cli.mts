import { main } from './fixed-on-integration.mts';
import { localHistory } from './history/history.mts';

const INT32_BYTES = 4;

main(process.argv.slice(2), process.env, {
  out: process.stdout,
  err: process.stderr,
  history: () => localHistory(),
  pause: (milliseconds) => {
    Atomics.wait(new Int32Array(new SharedArrayBuffer(INT32_BYTES)), 0, 0, milliseconds);
  },
});
