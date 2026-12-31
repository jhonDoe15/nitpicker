import type { JavaEnvironment, JavaPolicy, JavaSpawn } from '../../adapters/typed/java-values.mts';
import type { PinnedTools } from '../../catalog/java-build.mts';
import type { KotlinSetup } from '../kotlin/kotlin-setup.mts';
import type { mavenScope } from '../reactor/maven-scope.mts';
import type { ResolvedClasspaths, MavenModule, ToolClasspathLists } from './maven-values.mts';
import type { GuardProject } from './module-run.mts';
import type { FailedModule } from '../reactor/failed-modules.mts';

export type MavenRun = {
  readonly projectRoot: string;
  readonly mavenRoot: string;
  readonly maven: string | undefined;
  readonly spawn: JavaSpawn | undefined;
  readonly timeoutMs: number | undefined;
  readonly pinned: PinnedTools;
  readonly quick: boolean;
  readonly mutationOff: boolean;
};
export type AnalyzedModule = {
  readonly module: MavenModule;
  readonly classpaths: ResolvedClasspaths;
  readonly environment?: JavaEnvironment | undefined;
};
export type AnalyzeRequest = MavenRun & {
  readonly analyzed: readonly AnalyzedModule[];
  readonly policy: JavaPolicy;
  readonly kotlin: KotlinSetup;
  readonly work: string;
  readonly pitDeadline: number | undefined;
  readonly tools: ToolClasspathLists;
  readonly configs: unknown;
  readonly since: number;
  readonly project: GuardProject;
  readonly testsSkipped: boolean;
  readonly environment: JavaEnvironment;
};
export type ToolsRequest = {
  readonly modules: readonly MavenModule[];
  readonly analyzed: readonly AnalyzedModule[];
  readonly policy: JavaPolicy;
  readonly pinned: PinnedTools;
  readonly kotlin: KotlinSetup;
};
export type MavenPresetOptions = {
  readonly maven?: string | undefined;
  readonly policy?: JavaPolicy | undefined;
  readonly configs?: unknown;
  readonly environment?: JavaEnvironment | undefined;
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
  readonly pitDeadline?: number | undefined;
  readonly warn?: { readonly write: (text: string) => unknown } | undefined;
  readonly onModules?: ModulesListener | undefined;
};
type ModulesListener = (modules: readonly MavenModule[]) => void;
export type MavenPresetRun = {
  /** The Gradle project path of each module folder, when Gradle answered for the modules. */
  readonly gradlePaths?: Readonly<Record<string, string>> | undefined;
  readonly moduleDirs: string[];
  readonly testsFailures: unknown[];
  readonly formatAdvice: unknown;
  readonly notAffected: string[];
  readonly failedModules: readonly FailedModule[];
  /** Whether the run holds the whole reactor: every module that builds classes was checked. */
  readonly complete: boolean;
  readonly unseenModules: boolean;
  readonly buildIndexReport: string;
  readonly awaitBuildIndex: () => void;
};
export type Prepared = {
  readonly modules: MavenModule[];
  readonly reactor: MavenModule[];
  readonly built: MavenModule[];
  readonly scope: ReturnType<typeof mavenScope<MavenModule>>;
  readonly kotlin: KotlinSetup;
  readonly since: number;
  readonly analyzed: AnalyzedModule[];
  readonly tools: ToolClasspathLists;
  readonly timedOut: unknown[];
  readonly failed: readonly FailedModule[];
};
export type ReadModules = {
  readonly modules: MavenModule[];
  readonly reactor: MavenModule[];
  readonly built: MavenModule[];
  readonly scope: ReturnType<typeof mavenScope<MavenModule>>;
  readonly effectivePom: string;
};

export type PrepareRequest = {
  readonly policy: JavaPolicy;
  readonly environment: JavaEnvironment;
  readonly configs: unknown;
  readonly work: string;
  readonly onModules: ModulesListener | undefined;
};
