import path from 'node:path';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { isFile } from '../../../../../../shared/filesystem.mts';
import { configuredCompiler, nativeCompilerPath } from '../../../typed-engine/compiler-binary.mts';

export type TypesSource = { readonly compiler: string; readonly project: string };

/** The compiler and the tsconfig the engine's typed rules read a project with, when it has both. */
export function typesSource({
  projectRoot,
  projectConfigPath,
  environment,
}: {
  readonly projectRoot: string;
  readonly projectConfigPath: string | undefined;
  readonly environment: Environment;
}): TypesSource | undefined {
  const compiler = nativeCompilerPath({ compiler: configuredCompiler(environment), environment });
  const project = projectConfigPath ?? path.join(projectRoot, 'tsconfig.json');
  return compiler === undefined || !isFile(project) ? undefined : { compiler, project };
}
