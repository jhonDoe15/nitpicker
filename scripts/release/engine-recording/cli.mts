import path from 'node:path';
import { recordEngine } from './engine-recording.mts';

const [engine, recordings] = process.argv.slice(2);
if (engine === undefined || recordings === undefined) {
  throw new Error(
    'usage: cli.mts <engine built with -Cprofile-generate> <folder for the recordings>',
  );
}
const calls = recordEngine(path.resolve(engine), process.cwd(), path.resolve(recordings));
process.stdout.write(`Recorded ${String(calls)} calls of the engine\n`);
