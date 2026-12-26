import { existsSync } from 'node:fs';
import path from 'node:path';
import {
  changedByTypescript7,
  needsOlderCompiler,
} from '../../../adapters/typecheck/removed-options/typescript7-config.mts';
import { coveringAncestorTsconfig } from '../../project-configs/typescript/ancestor-tsconfig.mts';
import { PROJECT_TSCONFIG } from '../tsconfig-files.mts';

function typecheckConfig(projectRoot: string): string | undefined {
  const own = path.join(projectRoot, PROJECT_TSCONFIG);
  if (existsSync(own)) {
    return own;
  }
  const covering = coveringAncestorTsconfig(projectRoot);
  return covering === undefined ? undefined : path.resolve(projectRoot, covering.extended);
}

export function typecheckServed(projectRoot: string): boolean {
  const config = typecheckConfig(projectRoot);
  return config !== undefined && !changedByTypescript7(config);
}

/** Whether tsrs refuses the project's config, so that JavaScript TypeScript compiles it inside the runner. */
export function compiledInRunner(projectRoot: string): boolean {
  const config = typecheckConfig(projectRoot);
  return config !== undefined && needsOlderCompiler(config);
}
