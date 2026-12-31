import { existsSync } from 'node:fs';
import path from 'node:path';
import type { EngineEnvironment } from '../../../../../shared/engine/engine-run.mts';
import type { RunNote } from '../../../../../shared/values/findings.mts';
import { detectorsLeft, keepsSpotbugsJvm } from '../detectors/spotbugs-plan.mts';
import { ON_ENGINE } from '../spotbugs-patterns.mts';
import { SPOTBUGS_ENGINE_SARIF } from './spotbugs-engine-notice.mts';

export function leftDetectorNotes(
  reportRoots: readonly string[],
  environment: EngineEnvironment,
): RunNote[] {
  const count = detectorsLeft(ON_ENGINE, environment).length;
  const alone = reportRoots.some((root) => existsSync(path.join(root, SPOTBUGS_ENGINE_SARIF)));
  if (count === 0 || !alone || keepsSpotbugsJvm(environment)) {
    return [];
  }
  return [
    {
      tool: 'spotbugs',
      message:
        `${String(count)} SpotBugs detectors that the engine does not have yet did not run, because ` +
        'SpotBugs itself no longer starts. Set NITPICKER_SPOTBUGS_JVM=1 to run them.',
    },
  ];
}
