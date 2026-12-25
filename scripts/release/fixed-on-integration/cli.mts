import { main } from './fixed-on-integration.mts';
import { localHistory } from './history/history.mts';

main(process.argv.slice(2), process.env, {
  out: process.stdout,
  err: process.stderr,
  history: () => localHistory(),
});
