import { readFileSync } from 'node:fs';
import { runSummary } from './summarize.mts';

process.exitCode = runSummary(process.argv[2], (file) => readFileSync(file, 'utf8'), {
  stdout: (text) => process.stdout.write(text),
  stderr: (text) => process.stderr.write(text),
});
