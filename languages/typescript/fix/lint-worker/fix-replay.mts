import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { ENGINE_FINDINGS_FILE } from '../../../../shared/engine/engine-findings-file.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { LISTED_FILES_VARIABLE } from '../../adapters/oxlint/plan/listed-files.mts';
import { engineReplay } from '../../adapters/oxlint/run/engine-pass.mts';
import { fixesOnEngine } from '../../preset/eslint-plugin/engine/engine-requests.mts';
import { fixPlanner } from './fix-plan.mts';

export type FixReplay = (
  files: readonly string[],
  directory: string,
) => Promise<string | undefined>;

const PROJECT_CONFIG = 'NITPICKER_DIFF_ESLINT_PROJECT_CONFIG';
const TYPED_SWITCH = 'NITPICKER_TYPED_LINT_ENGINE';
const ALWAYS = 'always';

export function fixReplay(projectRoot: string, environment: Environment): FixReplay {
  if (findEngine(environment) === undefined) {
    return () => Promise.resolve(undefined);
  }
  const plan = fixPlanner(projectRoot, fixesOnEngine);
  return async (files, directory) => {
    const list = path.join(directory, 'files.json');
    writeFileSync(list, JSON.stringify(files.map((file) => path.posix.normalize(file))));
    process.env[LISTED_FILES_VARIABLE] = list;
    const engine = await engineReplay({
      plan: await plan(),
      projectRoot,
      projectConfigPath: environment[PROJECT_CONFIG],
      environment: { ...environment, [TYPED_SWITCH]: environment[TYPED_SWITCH] ?? ALWAYS },
      timeoutMs: undefined,
      directory,
    });
    return engine.environment[ENGINE_FINDINGS_FILE];
  };
}
