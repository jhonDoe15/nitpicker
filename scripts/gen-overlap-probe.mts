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
import { fieldAt } from './json/fields.mts';
import { driftReport, runOptions, sourcesOf } from './overlap-probe/probe-inputs.mts';

const STDERR = 2;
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
