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
};
/** A project without the `java` plugin, such as a platform. It is not checked, but changes in it reach its users. */
export type OtherProject = Pick<
  AnsweredModule,
  'path' | 'directory' | 'buildDirectory' | 'requires'
>;
/** A project or included build with code that is not checked. What it uses counts as used. */
export type UnreadProject = Pick<AnsweredModule, 'path' | 'requires'>;
export type GradleAnswer = {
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

function listIn(folder: string, name: string): readonly unknown[] {
  return listOf(parseJson(readFileSync(path.join(folder, name), 'utf8')));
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
    others: listIn(folder, 'other-projects.json').map((other) => ({
      ...projectOf(other),
      directory: textOf(fieldOf(other, 'directory')),
      buildDirectory: textOf(fieldOf(other, 'buildDirectory')),
    })),
    unread: listIn(folder, 'unread-projects.json').map(projectOf),
    tools: Object.fromEntries(Object.entries(tools).map(([name, jars]) => [name, textsOf(jars)])),
  };
}
