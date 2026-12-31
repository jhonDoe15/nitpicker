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
};
export type GradleSet = AnsweredSet & {
  readonly runtimeClasspath: string[];
  readonly outsideFolders: string[];
};
export type GradleAnswer = {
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
  return {
    ...foldersOf(value),
    name: textOf(fieldOf(value, 'name')),
    test: fieldOf(value, 'test') === true,
    sources: textsOf(fieldOf(value, 'sources')),
    excluded: textsOf(fieldOf(value, 'excluded')),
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
    tools: Object.fromEntries(Object.entries(tools).map(([name, jars]) => [name, textsOf(jars)])),
  };
}
