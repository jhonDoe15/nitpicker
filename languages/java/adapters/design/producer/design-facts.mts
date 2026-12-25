import {
  appendFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { isGeneratedJvm } from '../../generated/generated-sources.mts';
import { toolJava } from './design-jdk.mts';
import { compileDesignProgram, runDesignProgram } from './design-program.mts';
import { modelDepth } from '../../../../../shared/engine/model/model-depth.mts';
import {
  type EngineFactsRequest,
  engineFacts,
} from '../../../../../shared/engine/model/engine-facts.mts';
import { removeQuietly } from '../../../../../shared/values/cleanup/remove-quietly.mts';
import type { JavaEnvironment, JavaSpawn } from '../../typed/java-values.mts';
import type { EngineHooks } from '../../../../../shared/engine/engine-run.mts';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';
import { byText } from '../../../../../shared/text-order/by-text.mts';
import { fieldOf, fieldsOf, listOf, numberOr } from '../../../../../shared/values/readers.mts';
import { writePieces } from '../../../../../shared/values/json/pieces/json-pieces.mts';
import { jsonFile } from '../../../../../shared/values/json/json-file.mts';
import { liesUnderRoot, ownFilesOf, underRoot } from '../../../builds/paths/module-path.mts';

export type DesignModule = {
  readonly dir: string;
  readonly sourceRoots: readonly string[];
  readonly testSourceRoots?: readonly string[] | undefined;
  readonly published: boolean;
  readonly sourceJava?: unknown;
};
type SourceJava = { readonly java: string; readonly feature: number };
type ProgramInput = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly work: string;
  readonly target: string;
  readonly java: string | undefined;
  readonly environment: JavaEnvironment | undefined;
  readonly spawn: JavaSpawn | undefined;
};
type FactsRequest = {
  readonly projectRoot: string;
  readonly modules: readonly DesignModule[];
  readonly output?: string | undefined;
  readonly environment?: JavaEnvironment | undefined;
  readonly spawn?: JavaSpawn | undefined;
};

const SKIPPED_FILES = new Set(['module-info.java', 'package-info.java']);

function javaFilesUnder(projectRoot: string, sourceRoot: string): string[] {
  const directory = resolveInside(projectRoot, sourceRoot);
  if (directory === undefined || !existsSync(directory)) {
    return [];
  }
  return readdirSync(directory, { recursive: true, encoding: 'utf8' })
    .map((name) => name.replaceAll('\\', '/'))
    .filter((name) => name.endsWith('.java') && !SKIPPED_FILES.has(path.posix.basename(name)))
    .map((name) => underRoot(sourceRoot.replaceAll('\\', '/'), name));
}

export function designSourceFiles(projectRoot: string, modules: readonly DesignModule[]): string[] {
  const files = new Set(
    modules.flatMap((module) => {
      const ownFiles = ownFilesOf(projectRoot, module.testSourceRoots ?? []);
      return module.sourceRoots.flatMap((root) =>
        javaFilesUnder(projectRoot, root).filter(ownFiles(root)),
      );
    }),
  );
  return [...files].filter((file) => !isGeneratedJvm(projectRoot, file)).toSorted(byText);
}

export function designPackages(
  modules: readonly DesignModule[],
): { readonly root: string; readonly published: boolean }[] {
  return modules.length < 2
    ? []
    : modules.map((module) => ({ root: module.dir, published: module.published }));
}

function publishedRoots(modules: readonly DesignModule[]): string[] {
  return modules
    .filter((module) => module.published)
    .flatMap((module) => module.sourceRoots.map((root) => root.replaceAll('\\', '/')));
}

function isPublishedType(type: unknown, roots: readonly string[]): boolean {
  const file = fieldOf(type, 'file');
  return (
    fieldOf(type, 'exported') === true &&
    typeof file === 'string' &&
    roots.some((root) => liesUnderRoot(root, file))
  );
}

export function markPublished(
  types: readonly unknown[],
  modules: readonly DesignModule[],
): unknown[] {
  const roots = publishedRoots(modules);
  return types.map((type) =>
    isPublishedType(type, roots) ? { ...fieldsOf(type), published: true } : type,
  );
}

function sourceJavaOf(value: unknown): SourceJava | undefined {
  const java = fieldOf(value, 'java');
  return typeof java === 'string'
    ? { java, feature: numberOr(fieldOf(value, 'feature'), 0) }
    : undefined;
}

export function sourceJava(
  modules: readonly Pick<DesignModule, 'sourceJava'>[],
): string | undefined {
  return modules
    .map((module) => sourceJavaOf(module.sourceJava))
    .filter((source) => source !== undefined)
    .filter(({ java }) => !path.isAbsolute(java) || existsSync(java))
    .reduce<SourceJava | undefined>(
      (best, source) => (best === undefined || source.feature > best.feature ? source : best),
      undefined,
    )?.java;
}

function programFacts({
  projectRoot,
  files,
  work,
  target,
  java,
  environment,
  spawn,
}: ProgramInput): unknown {
  if (files.length === 0) {
    return { modules: [], types: [], callables: [] };
  }
  const fileList = path.join(work, 'files.txt');
  writePieces(
    files.map((file) => `${file}\n`),
    (text) => {
      appendFileSync(fileList, text);
    },
  );
  const spawned = spawn === undefined ? {} : { spawn };
  const jdk = toolJava({ java, environment, ...spawned });
  runDesignProgram({
    classes: compileDesignProgram({ environment, java: jdk, ...spawned }),
    projectRoot,
    fileList,
    output: target,
    java: jdk,
    ...spawned,
  });
  return jsonFile(target);
}

type DesignTypes = {
  readonly modules: readonly unknown[];
  readonly types: readonly unknown[];
};

export function designTypesOnEngine(
  request: EngineFactsRequest,
  hooks: EngineHooks = {},
): DesignTypes | undefined {
  const facts = engineFacts(['java-design-facts'], request, hooks);
  if (facts === undefined) {
    return undefined;
  }
  return { modules: listOf(fieldOf(facts, 'modules')), types: listOf(fieldOf(facts, 'types')) };
}

export function produceDesignFacts({
  projectRoot,
  modules,
  output,
  environment,
  spawn,
}: FactsRequest): Readonly<Record<string, unknown>> {
  const files = designSourceFiles(projectRoot, modules);
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-design-'));
  try {
    const target = output ?? path.join(work, 'design-facts.json');
    mkdirSync(path.dirname(target), { recursive: true });
    rmSync(target, { force: true });
    const facts = programFacts({
      projectRoot,
      files,
      work,
      target,
      java: sourceJava(modules),
      environment,
      spawn,
    });
    const bundle = {
      ...fieldsOf(facts),
      types: markPublished(listOf(fieldOf(facts, 'types')), modules),
      packages: designPackages(modules),
      depth: modelDepth({ language: 'java', projectRoot, files, environment: environment ?? {} }),
    };
    writeFileSync(target, `${JSON.stringify(bundle)}\n`);
    return bundle;
  } finally {
    removeQuietly(work);
  }
}
