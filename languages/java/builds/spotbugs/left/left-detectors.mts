import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineEnvironment } from '../../../../../shared/engine/engine-run.mts';
import type { RunNote } from '../../../../../shared/values/findings.mts';
import { detectorsLeft, keepsSpotbugsJvm } from '../detectors/spotbugs-plan.mts';
import { ON_ENGINE } from '../spotbugs-patterns.mts';
import {
  SPOTBUGS_ENGINE_LEFT_OUT,
  SPOTBUGS_ENGINE_SARIF,
} from '../results/spotbugs-engine-notice.mts';

const RUN_THEM = 'Set NITPICKER_SPOTBUGS_JVM=1 to run them.';

function leftOutIn(root: string): number {
  const file = path.join(root, SPOTBUGS_ENGINE_LEFT_OUT);
  return existsSync(file) ? Number(readFileSync(file, 'utf8')) : 0;
}

function lombokNote(leftOut: number): string {
  return leftOut === 0
    ? ''
    : `In modules that use Lombok up to ${String(leftOut)} more patterns did not run, because the ` +
        'engine does not see all the code Lombok writes. ';
}

export function leftDetectorNotes(
  reportRoots: readonly string[],
  environment: EngineEnvironment,
): RunNote[] {
  const count = detectorsLeft(ON_ENGINE, environment).length;
  const onEngine = reportRoots.filter((root) => existsSync(path.join(root, SPOTBUGS_ENGINE_SARIF)));
  if (count === 0 || onEngine.length === 0 || keepsSpotbugsJvm(environment)) {
    return [];
  }
  const leftOut = onEngine.reduce((most, root) => Math.max(most, leftOutIn(root)), 0);
  return [
    {
      tool: 'spotbugs',
      message:
        `SpotBugs detectors missing from this run: ${String(count)}. The engine does not have them in ` +
        `full yet, and SpotBugs itself no longer starts. ${lombokNote(leftOut)}${RUN_THEM}`,
    },
  ];
}
