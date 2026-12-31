import type { JavaEnvironment, JavaSpawn } from '../../adapters/typed/java-values.mts';
import type { AnsweredSet, SourceFolders } from '../compile-sets/answered-sets.mts';
import type { CompilerSettings } from '../compile-sets/compiler-types.mts';
import type { JacocoSettings, ModuleLayout } from '../configuration/module-layout.mts';
import type { MavenDependency, ModuleClasspaths } from '../configuration/maven-classpaths.mts';
import type { KotlinRoots } from './kotlin-types.mts';

export const MAVEN_REPORT_DIRECTORY = 'target/nitpicker';

export type ToolClasspathLists = Record<string, string[]>;
export type ToolDependencies = Record<string, string[]>;
export type ToolEntry = { readonly name: string; readonly coordinates: string[] };
export type ToolSetRequest = {
  readonly projectRoot: string;
  readonly maven?: string | undefined;
  readonly tools: Readonly<Record<string, readonly string[]>>;
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
  readonly environment?: JavaEnvironment | undefined;
};

export type ModuleLinks = {
  readonly artifacts: readonly string[];
  readonly paths: readonly string[];
};
export type AnsweredDependency = {
  readonly configuration: string;
  readonly group: string;
  readonly name: string;
  readonly archives: readonly string[];
};
export type MutationRun = {
  readonly name: string;
  readonly tests: readonly string[];
  readonly classpath: readonly string[];
  readonly jvmArgs: readonly string[];
  readonly options?: readonly string[] | undefined;
  readonly launcher: readonly string[];
  readonly java?: string | undefined;
};
export type FailureReports = {
  readonly folders: readonly string[];
  readonly since: number;
};
/** What Gradle answered about a module, which a Maven module reads from its POM instead. */
export type AnsweredParts = {
  /** The checked folder, from which the reports of an answered module name its files. */
  readonly projectRoot: string;
  /** The build folders of every project inside the checked folder. */
  readonly buildFolders: readonly string[];
  readonly sets: readonly AnsweredSet[];
  readonly otherSets: readonly SourceFolders[];
  readonly writtenFolders: readonly string[];
  readonly dependencies: readonly AnsweredDependency[];
  /** What PIT needs of each test task, in place of the module's one test class path. */
  readonly mutationRuns?: readonly MutationRun[] | undefined;
  /** The test source sets no test task runs. */
  readonly unrunTestSets?: readonly {
    readonly name: string;
    readonly sourceRoots: readonly string[];
  }[];
};
export type MavenModule = ModuleLayout &
  JacocoSettings & {
    readonly basedir: string;
    readonly pomFile: string;
    readonly coordinates: string;
    readonly packaging: string;
    readonly parallelPlugins: boolean;
    readonly links: ModuleLinks;
    readonly buildDirectory: string;
    readonly surefireReports: string;
    readonly failsafeReports: string;
    readonly testReportFolders?: readonly (readonly [string, string])[] | undefined;
    readonly failureReports?: FailureReports | undefined;
    readonly runsFailsafe: boolean;
    readonly testJvmArgs: string[];
    readonly integrationTestJvmArgs: string[];
    readonly published: boolean;
    readonly archunitIncludes: string | undefined;
    readonly compiler: CompilerSettings | undefined;
    readonly requires: string[];
    readonly kotlin: KotlinRoots | undefined;
    readonly answered?: AnsweredParts | undefined;
  };
export type Classpaths = ModuleClasspaths & {
  readonly runtimeModules?: readonly string[] | undefined;
};
export type ResolvedClasspaths = Classpaths & {
  readonly dependencies: readonly MavenDependency[];
};
