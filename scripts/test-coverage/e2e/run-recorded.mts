import path from 'node:path';
import { recordChildCoverage, trackedSources } from './record.mts';

const root = path.resolve(import.meta.dirname, '../../..');
const command = process.argv.slice(3);

process.exitCode = await recordChildCoverage({
  root,
  output: String(process.argv[2]),
  command,
  sources: trackedSources(root),
  environment: process.env,
  warn: (message) => {
    process.stderr.write(`child coverage: ${message}\n`);
  },
});
