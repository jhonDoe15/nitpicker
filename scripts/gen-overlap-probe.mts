import { realpathSync, writeFileSync, writeSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import {
  PROBE_FILE,
  currentDrift,
  printProbe,
  readProbe,
  runProbe,
  withEngineGaps,
} from '../languages/java/adapters/overlaps/test-support/probe-run.mts';
import { fieldAt, fieldsOf } from './json/fields.mts';

const OPTIONS = ['gradle', 'maven', 'build'];
const STDERR = 2;

function sourcesOf(value: unknown): Record<string, string> {
  return Object.fromEntries(
    Object.entries(fieldsOf(value) ?? {}).flatMap(([file, text]) =>
      typeof text === 'string' ? [[file, text]] : [],
    ),
  );
}

function runOptions(argv: readonly string[]): Record<string, string> {
  return Object.fromEntries(
    OPTIONS.flatMap((name) => {
      const prefix = `--${name}=`;
      const given = argv.find((argument) => argument.startsWith(prefix));
      return given === undefined ? [] : [[name, given.slice(prefix.length)]];
    }),
  );
}

function driftReport({
  added,
  removed,
  closedGaps,
}: {
  readonly added: readonly string[];
  readonly removed: readonly string[];
  readonly closedGaps: readonly string[];
}): string {
  return [
    'Stale overlap probe fixture (run npm run gen:overlap-probe):',
    ...removed.map((line) => `- ${line}`),
    ...added.map((line) => `+ ${line}`),
    ...closedGaps.map((line) => `engine reports it now, remove it from ENGINE_GAPS: ${line}`),
  ].join('\n');
}

if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  const options = { ...runOptions(process.argv), environment: process.env };
  if (process.argv.includes('--check')) {
    const drift = currentDrift(options);
    if (!drift.formatted || drift.closedGaps.length > 0) {
      writeSync(STDERR, `${driftReport(drift)}\n`);
      process.exitCode = 1;
    }
  } else {
    const committed = readProbe();
    const fresh = runProbe(sourcesOf(fieldAt(committed, 'sources')), options);
    writeFileSync(PROBE_FILE, printProbe(withEngineGaps(fresh, committed)));
  }
}
