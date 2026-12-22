import { writeFileSync, writeSync } from 'node:fs';
import {
  PROBE_FILE,
  currentDrift,
  printProbe,
  readProbe,
  runProbe,
  withEngineGaps,
} from '../languages/java/adapters/overlaps/test-support/probe-run.mts';
import { probeCommand } from './overlap-probe/probe-command.mts';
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

const options = { ...runOptions(process.argv), environment: process.env };
process.exitCode = probeCommand(process.argv, {
  drift: () => currentDrift(options),
  regenerate() {
    const committed = readProbe();
    const fresh = runProbe(sourcesOf(fieldAt(committed, 'sources')), options);
    writeFileSync(PROBE_FILE, printProbe(withEngineGaps(fresh, committed)));
  },
  report(drift) {
    writeSync(STDERR, `${driftReport(drift)}\n`);
  },
});
