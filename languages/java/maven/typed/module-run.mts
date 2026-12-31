import type { JavaEnvironment, JavaSpawn } from '../../adapters/typed/java-values.mts';
import type { PinnedTools } from '../../catalog/java-build.mts';
import type { ToolClasspaths } from './kotlin-types.mts';
import type { MavenModule, ResolvedClasspaths } from './maven-values.mts';

export type SpawnSettings = {
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
};
export type ModuleTools = SpawnSettings & {
  readonly module: MavenModule;
  readonly reportDir: string;
  readonly tools: ToolClasspaths;
  readonly configs: unknown;
  readonly environment: JavaEnvironment;
};
export type GuardProject = {
  readonly projectRoot: string;
  readonly baselineRoot: string | undefined;
  readonly reactor: readonly string[];
};
export type JavaStyle = {
  readonly javaStyle: string | undefined;
  readonly indentation: string;
  readonly formatterFlags: readonly string[];
  readonly formatterVersion?: string | undefined;
};
export type GuardRun = ModuleTools & {
  readonly classpaths: Pick<ResolvedClasspaths, 'mainCompile' | 'testCompile' | 'dependencies'>;
  readonly pinned: PinnedTools;
  readonly project: GuardProject;
  readonly engineFamilies: boolean;
};
