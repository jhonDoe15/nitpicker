import path from 'node:path';
import { gitLines } from '../../ci/git-listing.mts';
import { main } from './engine-recording.mts';

const GIT_TIMEOUT_MS = 60_000;

const root = process.cwd();
process.exitCode = main(process.argv.slice(2), {
  root,
  tracked: (...patterns) =>
    gitLines(['-c', 'core.quotePath=false', 'ls-files', '--', ...patterns], {
      cwd: root,
      timeoutMs: GIT_TIMEOUT_MS,
    }),
  javaFiles: (folder) =>
    gitLines(['-c', 'core.quotePath=false', 'ls-files', '--', '*.java'], {
      cwd: path.resolve(root, folder),
      timeoutMs: GIT_TIMEOUT_MS,
    }),
  environment: process.env,
  out: process.stdout,
  err: process.stderr,
});
