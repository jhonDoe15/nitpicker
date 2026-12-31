import path from 'node:path';
import type {
  AnsweredModule,
  GradleSet,
  OtherProject,
} from '../../builds/gradle-answer/read-answer.mts';
import { isInsideDirectory } from '../../../../shared/paths/contained-path.mts';
import type { JavaEnvironment } from '../../adapters/typed/java-values.mts';
import type { AnalyzedModule } from '../typed/maven-build-types.mts';
import type {
  AnsweredParts,
  FailureReports,
  MavenModule,
  ResolvedClasspaths,
} from '../typed/maven-values.mts';

type Answered = {
  readonly projectRoot: string;
  readonly modules: readonly AnsweredModule[];
  readonly others: readonly OtherProject[];
  readonly run?: 'quick' | 'full';
};
type BuildFolders = Pick<AnsweredParts, 'projectRoot' | 'buildFolders'>;
type Sets = { readonly main: GradleSet; readonly tests: readonly GradleSet[] };

const NO_TESTS = 'no-test-classes';

function setsOf({ path: name, sets }: AnsweredModule): Sets {
  const main = sets.find((set) => !set.test);
  if (main === undefined) {
    throw new Error(`Gradle's answer names no main source set for ${name}`);
  }
  return { main, tests: sets.filter((set) => set.test) };
}

function unique(lists: readonly (readonly string[])[]): string[] {
  return [...new Set(lists.flat())];
}

function reportFolders({ tests }: AnsweredModule): [string, string][] {
  return [
    ...(tests?.tasks ?? []).map(({ name, results }): [string, string] => [name, results]),
    ...(tests?.archunit ?? []).map((folder): [string, string] => ['archunit', folder]),
  ].toSorted((left, right) => left[1].localeCompare(right[1]));
}

function failureReports({ tests }: AnsweredModule): FailureReports {
  return { folders: tests?.results ?? [], since: tests?.since ?? 0 };
}

function answeredParts(
  answer: AnsweredModule,
  build: BuildFolders,
  run: Answered['run'],
): AnsweredParts {
  const tasks = answer.tests?.tasks ?? [];
  return {
    ...build,
    sets: answer.sets,
    otherSets: answer.otherSets,
    writtenFolders: answer.writtenFolders,
    dependencies: answer.dependencies,
    mutationRuns: tasks.flatMap(({ name, mutation }) =>
      mutation === undefined ? [] : [{ name, ...mutation }],
    ),
    unrunTestSets: run === 'quick' ? [] : setsOf(answer).tests.filter((set) => !set.ran),
  };
}

function describeModule(
  answer: AnsweredModule,
  build: BuildFolders,
  run: Answered['run'],
): MavenModule {
  const { directory, buildDirectory } = answer;
  const { main, tests } = setsOf(answer);
  const test = tests.find((set) => set.name === 'test') ?? tests[0];
  return {
    basedir: directory,
    pomFile: answer.buildFile,
    coordinates: answer.path,
    packaging: 'jar',
    parallelPlugins: true,
    links: { artifacts: [], paths: [] },
    buildDirectory,
    outputDirectory: main.classDirectory,
    testOutputDirectory: test?.classDirectory ?? path.join(buildDirectory, NO_TESTS),
    sourceRoots: [...main.sourceRoots],
    testSourceRoots: unique(tests.map((set) => set.sourceRoots)),
    resourceRoots: [...main.resourceRoots],
    outsideSourceRoots: unique(answer.sets.map((set) => set.outsideFolders)),
    jacocoDestFiles: (answer.tests?.tasks ?? []).flatMap(({ execution }) => execution ?? []),
    jacocoAgentVersion: undefined,
    surefireReports: path.join(buildDirectory, 'test-results/test'),
    failsafeReports: path.join(buildDirectory, 'test-results/integrationTest'),
    testReportFolders: reportFolders(answer),
    failureReports: failureReports(answer),
    runsFailsafe: false,
    testJvmArgs: [],
    integrationTestJvmArgs: [],
    published: answer.published,
    archunitIncludes: answer.tests?.includes,
    compiler: { ...main.compiler, test: test?.compiler },
    requires: answer.requires,
    kotlin: undefined,
    answered: answeredParts(answer, build, run),
  };
}

function builds({ sets, buildDirectory }: AnsweredModule, entry: string): boolean {
  return (
    sets.some((set) => set.classFolders.includes(entry)) ||
    (entry.endsWith('.jar') && isInsideDirectory(buildDirectory, entry))
  );
}

function runtimeModules(
  { projectRoot, modules }: Answered,
  module: AnsweredModule,
  entries: readonly string[],
): string[] {
  const used = entries.flatMap(
    (entry) => modules.find((other) => other !== module && builds(other, entry)) ?? [],
  );
  return [
    ...new Set(
      used.map(({ directory }) => path.relative(projectRoot, directory).replaceAll('\\', '/')),
    ),
  ];
}

function classpathsOf(answered: Answered, module: AnsweredModule): ResolvedClasspaths {
  const { main, tests } = setsOf(module);
  return {
    mainCompile: [...main.classpath],
    mainRuntime: main.runtimeClasspath,
    testCompile: unique(tests.map((set) => set.classpath)).filter(
      (entry) => entry !== main.classDirectory,
    ),
    testRuntime: unique([...tests.map((set) => set.runtimeClasspath), module.developmentClasspath]),
    runtimeModules: runtimeModules(answered, module, main.runtimeClasspath),
    dependencies: [],
  };
}

/** Gradle's answer as the modules and class paths that the checks of a Maven build start from. */
export function answeredModules(
  answered: Answered,
  environment: JavaEnvironment,
): (AnalyzedModule & { readonly environment: JavaEnvironment })[] {
  const { projectRoot, modules, others } = answered;
  const buildFolders = [...modules, ...others].map(({ buildDirectory }) => buildDirectory);
  return modules.map((module) => ({
    module: describeModule(module, { projectRoot, buildFolders }, answered.run),
    classpaths: classpathsOf(answered, module),
    environment: { ...environment, JAVA_HOME: module.javaHome },
  }));
}
