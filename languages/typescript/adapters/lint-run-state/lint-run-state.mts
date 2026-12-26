import path from 'node:path';
import type { Environment } from '../../../../shared/processes/environment.mts';
import {
  ENGINE_FINDINGS_FILE,
  replayEngineFindingsFrom,
} from '../../../../shared/engine/engine-findings-file.mts';
import {
  SEEDED_TREE_VARIABLE,
  seedTreesFrom,
} from '../../../../shared/project-files/seeded/seeded-trees.mts';

function environmentPath(environment: Environment, name: string): string | undefined {
  const value = environment[name];
  return value === undefined || value.length === 0 ? undefined : path.resolve(value);
}

export function shareLintRunState(environment: Environment): void {
  replayEngineFindingsFrom(environmentPath(environment, ENGINE_FINDINGS_FILE));
  seedTreesFrom(environmentPath(environment, SEEDED_TREE_VARIABLE));
}
