import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { insideFolder, isInsideDirectory } from '../../../../shared/paths/contained-path.mts';
import { chainOf } from '../../../../shared/traversal.mts';
import { parseJson } from '../../../../shared/values/readers.mts';
import { isFile } from '../../../../shared/filesystem.mts';
import { walkedRoots } from '../generated/walked-roots.mts';
import { javaFiles } from '../lint/java-files.mts';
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

const LOMBOK_CONFIG = 'lombok.config';
const LOMBOK_IMPORT = /^\s*import\s/mu;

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
  const text = JSON.stringify(value, (name, entry: unknown) => {
    if (UNKEYED.has(name)) {
      return undefined;
    }
    return entry instanceof Set || entry instanceof Map ? [...entry] : entry;
  });
  return parseJson(text);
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
      return isFile(value) ? [[name, contentOf(value)]] : [];
    })
    .sort(([left], [right]) => left.localeCompare(right));
}

function contentOf(file: string | undefined): string | undefined {
  if (file === undefined) {
    return undefined;
  }
  return isFile(file) ? readFileSync(file, 'utf8') : 'unreadable';
}

function append(target: unknown[], items: readonly unknown[]): void {
  for (const item of items) {
    target.push(item);
  }
}

function namedFiles(value: unknown): string[] {
  const found: string[] = [];
  const pending: unknown[] = [value];
  for (const next of pending) {
    if (typeof next === 'string' && path.isAbsolute(next) && isFile(next)) {
      found.push(next);
    } else if (typeof next === 'object' && next !== null) {
      append(pending, Object.values(next));
    }
  }
  return found;
}

function lombokConfigs(folder: string): string[] {
  return chainOf(folder, (directory) => {
    const parent = path.dirname(directory);
    return parent === directory ? undefined : parent;
  }).map((directory) => path.join(directory, LOMBOK_CONFIG));
}

function lombokConfigsBelow(folder: string): string[] {
  return existsSync(folder)
    ? readdirSync(folder, { recursive: true, encoding: 'utf8' })
        .filter((name) => path.basename(name) === LOMBOK_CONFIG)
        .map((name) => insideFolder(folder, name, 'Lombok configuration'))
    : [];
}

/** Whether a `lombok.config` of the module pulls in another file, which no key would follow. */
export function importsLombokConfig(inputs: ModuleInputs): boolean {
  return sourceFolders(inputs)
    .flatMap((folder) => [...lombokConfigs(folder), ...lombokConfigsBelow(folder)])
    .some((file) => isFile(file) && LOMBOK_IMPORT.test(readFileSync(file, 'utf8')));
}

function listedSources(inputs: ModuleInputs): string[] {
  const { module } = inputs;
  return javaFiles(
    walkedRoots(
      module,
      sourceFolders(inputs).filter((folder) => existsSync(folder)),
    ),
  );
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
      listed: listedSources(inputs),
      variables: variables(environment),
      springRoles: contentOf(springRoles),
      springRules: contentOf(springRules),
    },
    paths: [...new Set([...modulePaths(inputs), ...namedFiles(values)])].sort(),
  };
}
