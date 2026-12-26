import path from 'node:path';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { isFile } from '../../../../../../shared/filesystem.mts';
import { configuredCompiler, nativeCompilerPath } from '../../../typed-engine/compiler-binary.mts';

export type TypesSource = { readonly compiler: string; readonly project: string };

type TypesRequest = {
  readonly projectRoot: string;
  readonly projectConfigPath: string | undefined;
  readonly environment: Environment;
};

function projectConfig({ projectRoot, projectConfigPath }: TypesRequest): string {
  return projectConfigPath ?? path.join(projectRoot, 'tsconfig.json');
}

/** The compiler and the tsconfig the engine's typed rules read a project with, when it has both. */
export function typesSource(request: TypesRequest): TypesSource | undefined {
  const { environment } = request;
  const compiler = nativeCompilerPath({ compiler: configuredCompiler(environment), environment });
  const project = projectConfig(request);
  return compiler === undefined || !isFile(project) ? undefined : { compiler, project };
}

/** Whether the project has a tsconfig, so that only a missing compiler can keep its types from the engine. */
export function hasProjectConfig(request: TypesRequest): boolean {
  return isFile(projectConfig(request));
}
