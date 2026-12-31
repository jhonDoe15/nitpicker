import { existsSync, readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import {
  fieldOf,
  fieldsOf,
  listOf,
  optionalText,
  parseJson,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import type { AnsweredDependency } from '../../maven/typed/maven-values.mts';
import type { AnsweredSet, SourceFolders } from '../../maven/compile-sets/answered-sets.mts';

export type AnsweredModule = {
  readonly path: string;
  readonly directory: string;
  readonly buildDirectory: string;
  readonly buildFile: string;
  readonly published: boolean;
  readonly javaHome: string;
  readonly requires: string[];
  readonly sets: readonly GradleSet[];
  readonly otherSets: readonly SourceFolders[];
  readonly writtenFolders: string[];
  readonly developmentClasspath: string[];
  readonly dependencies: readonly AnsweredDependency[];
  /** Whether the change leaves the module alone, so that its tests did not run. */
  readonly change?: 'unaffected' | undefined;
  readonly tests?: AnsweredTests | undefined;
};
type AnsweredTests = {
  readonly tasks: readonly {
    readonly name: string;
    readonly results: string;
    readonly execution: string | undefined;
    readonly mutation?: MutationFacts | undefined;
  }[];
  readonly archunit: string[];
  readonly includes?: string | undefined;
  readonly results?: string[] | undefined;
  readonly since?: number | undefined;
};
type MutationFacts = {
  readonly tests: string[];
  readonly classpath: string[];
  readonly jvmArgs: string[];
  readonly options: string[];
  readonly launcher: string[];
  readonly java: string | undefined;
};
export type GradleSet = AnsweredSet & {
  readonly runtimeClasspath: string[];
  readonly ran: boolean;
};
/** A project without the `java` plugin, such as a platform. It is not checked, but changes in it reach its users. */
export type OtherProject = Pick<
  AnsweredModule,
  'path' | 'directory' | 'buildDirectory' | 'requires'
>;
type UnreadProject = Pick<AnsweredModule, 'path' | 'requires'>;
export type GradleAnswer = {
  /** Projects and included builds with code that is not checked. What they use counts as used. */
  readonly unread: readonly UnreadProject[];
  readonly others: readonly OtherProject[];
  readonly modules: readonly AnsweredModule[];
  readonly tools: Record<string, string[]>;
};

const VERSION = 1;

function foldersOf(value: unknown): {
  readonly sourceRoots: string[];
  readonly resourceRoots: string[];
} {
  return {
    sourceRoots: textsOf(fieldOf(value, 'sourceFolders')),
    resourceRoots: textsOf(fieldOf(value, 'resourceFolders')),
  };
}

function setOf(value: unknown): GradleSet {
  const compiler = fieldOf(value, 'compiler');
  const sources = textsOf(fieldOf(value, 'sources'));
  const listed = fieldOf(value, 'listed') ?? undefined;
  return {
    ...foldersOf(value),
    name: textOf(fieldOf(value, 'name')),
    test: fieldOf(value, 'test') === true,
    ran: fieldOf(value, 'ran') === true,
    sources,
    listed: listed === undefined ? sources : textsOf(listed),
    outsideFolders: textsOf(fieldOf(value, 'outsideFolders')),
    classFolders: textsOf(fieldOf(value, 'classFolders')),
    classDirectory: textOf(fieldOf(value, 'javaClasses')),
    classpath: textsOf(fieldOf(value, 'compileClasspath')),
    runtimeClasspath: textsOf(fieldOf(value, 'runtimeClasspath')),
    processorPath: textsOf(fieldOf(value, 'processorPath')),
    processorOutput: optionalText(fieldOf(value, 'processorOutput')),
    javac: textOf(fieldOf(value, 'javac')),
    compiler: {
      release: optionalText(fieldOf(compiler, 'release')),
      source: optionalText(fieldOf(compiler, 'source')),
      target: optionalText(fieldOf(compiler, 'target')),
      encoding: optionalText(fieldOf(compiler, 'encoding')),
      compilerArgs: textsOf(fieldOf(compiler, 'args')),
      proc: textsOf(fieldOf(compiler, 'args')).includes('-proc:none') ? 'none' : undefined,
      processorPaths: undefined,
      test: undefined,
    },
  };
}

function dependencyOf(value: unknown): AnsweredDependency {
  return {
    configuration: textOf(fieldOf(value, 'configuration')),
    group: textOf(fieldOf(value, 'group')),
    name: textOf(fieldOf(value, 'name')),
    archives: textsOf(fieldOf(value, 'archives')),
  };
}

function mutationOf(value: unknown): MutationFacts | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  return {
    tests: textsOf(fieldOf(value, 'tests')),
    classpath: textsOf(fieldOf(value, 'classpath')),
    jvmArgs: textsOf(fieldOf(value, 'jvmArgs')),
    options: textsOf(fieldOf(value, 'options')),
    launcher: textsOf(fieldOf(value, 'launcher')),
    java: optionalText(fieldOf(value, 'java')),
  };
}

function testsOf(value: unknown): AnsweredTests | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  return {
    tasks: listOf(fieldOf(value, 'tasks')).map((task) => ({
      name: textOf(fieldOf(task, 'name')),
      results: textOf(fieldOf(task, 'results')),
      execution: optionalText(fieldOf(task, 'execution')),
      mutation: mutationOf(fieldOf(task, 'mutation')),
    })),
    archunit: textsOf(fieldOf(value, 'archunit')),
    includes: optionalText(fieldOf(value, 'includes')),
    results: textsOf(fieldOf(value, 'results') ?? []),
    since: Number(fieldOf(value, 'since') ?? 0),
  };
}

export function moduleOf(value: unknown): AnsweredModule {
  const version = fieldOf(value, 'version');
  if (version !== VERSION) {
    throw new Error(`Gradle's answer has version ${textOf(version)}, not ${String(VERSION)}`);
  }
  const directory = textOf(fieldOf(value, 'directory'));
  return {
    path: textOf(fieldOf(value, 'path')),
    directory,
    buildDirectory: textOf(fieldOf(value, 'buildDirectory')),
    buildFile: optionalText(fieldOf(value, 'buildFile')) ?? path.join(directory, 'build.gradle'),
    published: fieldOf(value, 'published') === true,
    javaHome: textOf(fieldOf(value, 'javaHome')),
    requires: textsOf(fieldOf(value, 'requires')),
    sets: listOf(fieldOf(value, 'sets')).map(setOf),
    otherSets: listOf(fieldOf(value, 'otherSets')).map(foldersOf),
    writtenFolders: textsOf(fieldOf(value, 'writtenFolders')),
    developmentClasspath: textsOf(fieldOf(value, 'developmentClasspath')),
    dependencies: listOf(fieldOf(value, 'dependencies')).map(dependencyOf),
    change: fieldOf(value, 'unaffected') === true ? 'unaffected' : undefined,
    tests: testsOf(fieldOf(value, 'tests')),
  };
}

function listIn(file: string): readonly unknown[] {
  return listOf(parseJson(readFileSync(file, 'utf8')));
}

function projectOf(value: unknown): UnreadProject {
  return {
    path: textOf(fieldOf(value, 'path')),
    requires: textsOf(fieldOf(value, 'requires')),
  };
}

export function readAnswer(folder: string): GradleAnswer {
  const modules = path.join(folder, 'modules');
  if (!existsSync(modules)) {
    throw new Error('Gradle answered for no Java module: no project applies the java plugin');
  }
  const tools = fieldsOf(parseJson(readFileSync(path.join(folder, 'tools.json'), 'utf8')));
  return {
    modules: readdirSync(modules)
      .toSorted()
      .map((file) => moduleOf(parseJson(readFileSync(path.join(modules, file), 'utf8')))),
    others: listIn(path.join(folder, 'other-projects.json')).map((other) => ({
      ...projectOf(other),
      directory: textOf(fieldOf(other, 'directory')),
      buildDirectory: textOf(fieldOf(other, 'buildDirectory')),
    })),
    unread: listIn(path.join(folder, 'unread-projects.json')).map(projectOf),
    tools: Object.fromEntries(Object.entries(tools).map(([name, jars]) => [name, textsOf(jars)])),
  };
}
