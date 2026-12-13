import {
  engineOutput,
  isListable,
  type Environment,
} from '../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../shared/engine/engine-rows.mts';
import type { Unit } from '../near-duplicates/jvm-types.mts';
import { pathInside } from '../review-rules/java-sources.mts';

export type EngineUnit = Omit<Unit, 'imports'>;

type EngineLine = {
  readonly path?: string;
  readonly nearDuplicateUnits?: readonly EngineUnit[];
};

const parseLine: (text: string) => EngineLine = JSON.parse;

export function engineJavaUnits(
  projectRoot: string,
  files: readonly string[],
  environment: Environment = process.env,
): Map<string, readonly EngineUnit[]> | undefined {
  const listed = files
    .map((file) => ({ path: pathInside(projectRoot, file), display: file }))
    .filter((file) => isListable(file));
  return engineOutput('java-reuse', { files: listed, environment }, (out) => {
    const units = new Map<string, readonly EngineUnit[]>();
    for (const line of readEngineLinesSync(out, parseLine)) {
      if (typeof line.path === 'string' && line.nearDuplicateUnits !== undefined) {
        units.set(line.path, line.nearDuplicateUnits);
      }
    }
    return units;
  });
}
