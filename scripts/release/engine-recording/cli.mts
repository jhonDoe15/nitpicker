import path from 'node:path';
import { gitLines } from '../../ci/git-listing.mts';
import { recordEngine } from './engine-recording.mts';

const GIT_TIMEOUT_MS = 60_000;

const [engine, recordings] = process.argv.slice(2);
if (engine === undefined || recordings === undefined) {
  throw new Error(
    'usage: cli.mts <engine built with -Cprofile-generate> <folder for the recordings>',
  );
}
const root = process.cwd();
const calls = recordEngine({
  engine: path.resolve(engine),
  root,
  recordings: path.resolve(recordings),
  tracked: (...patterns) =>
    gitLines(['-c', 'core.quotePath=false', 'ls-files', '--', ...patterns], {
      cwd: root,
      timeoutMs: GIT_TIMEOUT_MS,
    }),
  environment: process.env,
});
process.stdout.write(`Recorded ${String(calls)} calls of the engine\n`);
