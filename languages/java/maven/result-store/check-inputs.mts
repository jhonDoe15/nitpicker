import { readFileSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { isInsideDirectory } from '../../../../shared/paths/contained-path.mts';
import { jdkHome } from '../programs/jdk-home.mts';
import type { ToolTask } from '../parallel/concurrent-tools.mts';
import type { JavaEnvironment } from '../../adapters/typed/java-values.mts';
import type { MavenModule, ResolvedClasspaths } from '../typed/maven-values.mts';

export type ModuleInputs = {
  readonly projectRoot: string;
  readonly module: MavenModule;
  readonly classpaths: ResolvedClasspaths;
  readonly environment: JavaEnvironment;
  readonly springRoles?: string | undefined;
  readonly springRules?: string | undefined;
};

export type CheckInputs = { readonly values: unknown; readonly paths: readonly string[] };

const UNKEYED = new Set([
  'reportDir',
  'environment',
  'timeoutMs',
  'spawn',
  'besideModules',
  'baselineRoot',
  'springRoles',
  'springRules',
]);
const UNKEYED_VARIABLES =
  /^NITPICKER_(?:CACHE|RUN_|JAVA_RESULT_STORE|PROCESS_LOG|ENGINE_CRASHES|ENGINE_LOG|TASK_MEMORY_MB)/u;
const BUILD_FOLDERS = ['generated-sources', 'generated-test-sources'];

function keyed(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map((entry) => keyed(entry));
  }
  if (value instanceof Set || value instanceof Map) {
    return keyed([...value]);
  }
  if (typeof value !== 'object' || value === null) {
    return value;
  }
  return Object.fromEntries(
    Object.entries(value)
      .filter(([name]) => !UNKEYED.has(name))
      .map(([name, entry]) => [name, keyed(entry)]),
  );
}

function isRunLocal(value: string): boolean {
  return path.isAbsolute(value) && isInsideDirectory(tmpdir(), value);
}

function variables(environment: JavaEnvironment): [string, string | undefined][] {
  return Object.entries(environment)
    .filter(([name]) => name.startsWith('NITPICKER_') && !UNKEYED_VARIABLES.test(name))
    .flatMap(([name, value]): [string, string | undefined][] => {
      if (value === undefined || !isRunLocal(value)) {
        return [[name, value]];
      }
      return isFile(value) ? [[name, contentOf(value, '/')]] : [];
    })
    .sort(([left], [right]) => left.localeCompare(right));
}

function contentOf(file: string | undefined, basedir: string): string | undefined {
  if (file === undefined) {
    return undefined;
  }
  try {
    return readFileSync(path.resolve(basedir, file), 'utf8');
  } catch {
    return 'unreadable';
  }
}

function isFile(candidate: string): boolean {
  return statSync(candidate, { throwIfNoEntry: false })?.isFile() === true;
}

function namedFiles(value: unknown): string[] {
  if (typeof value === 'string') {
    return path.isAbsolute(value) && isFile(value) ? [value] : [];
  }
  return typeof value === 'object' && value !== null
    ? Object.values(value).flatMap((entry) => namedFiles(entry))
    : [];
}

function lombokConfigs(folder: string): string[] {
  const parent = path.dirname(folder);
  return [path.join(folder, 'lombok.config'), ...(parent === folder ? [] : lombokConfigs(parent))];
}

function sourceFolders({ module }: ModuleInputs): string[] {
  const sets = [...(module.answered?.sets ?? []), ...(module.answered?.otherSets ?? [])];
  return [
    ...module.sourceRoots,
    ...module.testSourceRoots,
    ...module.resourceRoots,
    ...module.outsideSourceRoots,
    ...sets.flatMap((set) => [...set.sourceRoots, ...set.resourceRoots]),
    ...BUILD_FOLDERS.map((folder) => path.join(module.buildDirectory, folder)),
  ];
}

function answeredPaths({ module }: ModuleInputs): string[] {
  const sets = module.answered?.sets ?? [];
  return [
    ...sets.flatMap((set) => [
      ...set.sources,
      ...set.listed,
      ...set.classpath,
      ...set.processorPath,
      ...set.classFolders,
      set.classDirectory,
      ...(set.processorOutput === undefined ? [] : [set.processorOutput]),
      path.resolve(set.javac, '../../release'),
    ]),
    ...(module.answered?.dependencies ?? []).flatMap((dependency) => dependency.archives),
  ];
}

function modulePaths(inputs: ModuleInputs): string[] {
  const { module, classpaths, projectRoot, environment } = inputs;
  const folders = sourceFolders(inputs);
  return [
    ...folders,
    ...answeredPaths(inputs),
    ...folders.flatMap((folder) => lombokConfigs(folder)),
    module.outputDirectory,
    module.testOutputDirectory,
    module.pomFile,
    ...classpaths.mainCompile,
    ...classpaths.mainRuntime,
    ...classpaths.testCompile,
    ...classpaths.testRuntime,
    ...classpaths.dependencies.map((dependency) => dependency.file),
    path.join(projectRoot, 'config'),
    path.join(jdkHome(environment), 'release'),
  ];
}

export function checkInputs(task: ToolTask, inputs: ModuleInputs, code: string): CheckInputs {
  const { projectRoot, module, environment, springRoles, springRules } = inputs;
  const values = keyed(task.options);
  return {
    values: {
      code,
      projectRoot,
      basedir: module.basedir,
      task: task.name,
      options: values,
      variables: variables(environment),
      springRoles: contentOf(springRoles, module.basedir),
      springRules: contentOf(springRules, module.basedir),
    },
    paths: [...new Set([...modulePaths(inputs), ...namedFiles(values)])].sort(),
  };
}
