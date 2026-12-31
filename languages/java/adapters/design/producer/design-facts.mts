import { existsSync, mkdirSync, readdirSync, writeFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { isGeneratedJvm } from '../../generated/generated-sources.mts';
import { type EngineHooks, NOT_FOUND } from '../../../../../shared/engine/engine-run.mts';
import { engineAnswer } from '../../../../../shared/engine/model/engine-facts.mts';
import { modelDepth } from '../../../../../shared/engine/model/model-depth.mts';
import { noteMissingEngine } from '../../../../../shared/engine/notices/notice-scope.mts';
import type { JavaEnvironment } from '../../typed/java-values.mts';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';
import { byText } from '../../../../../shared/text-order/by-text.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { liesUnderRoot, ownFilesOf, underRoot } from '../../../builds/paths/module-path.mts';

export type DesignModule = {
  readonly dir: string;
  readonly sourceRoots: readonly string[];
  readonly testSourceRoots?: readonly string[] | undefined;
  readonly published: boolean;
};
type EngineRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly environment: JavaEnvironment;
  readonly engine?: EngineHooks | undefined;
};
type FactsRequest = {
  readonly projectRoot: string;
  readonly modules: readonly DesignModule[];
  readonly output?: string | undefined;
  readonly environment?: JavaEnvironment | undefined;
  readonly engine?: EngineHooks | undefined;
};

const SKIPPED_FILES = new Set(['module-info.java', 'package-info.java']);
const DESIGN_STEP = {
  step: 'design-facts',
  tool: 'design',
  label: 'Design',
  unchecked: 'The design rules',
  advice: 'Install or fix the engine to check them.',
};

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

function unreadFiles(handBacks: readonly unknown[]): { readonly unread?: string[] } {
  const unread = handBacks.map(
    (handBack) => `${textOf(fieldOf(handBack, 'file'))} (${textOf(fieldOf(handBack, 'detail'))})`,
  );
  return unread.length === 0 ? {} : { unread };
}

function engineFacts({ projectRoot, files, environment, engine }: EngineRequest): unknown {
  const none = { modules: [], types: [], callables: [] };
  if (files.length === 0) {
    return none;
  }
  const request = { projectRoot, files, environment };
  const { value, ended } = engineAnswer(['java-design-facts'], request, engine);
  if (ended === NOT_FOUND) {
    noteMissingEngine(DESIGN_STEP);
    return none;
  }
  if (value === undefined) {
    const why = ended.stderr.trim();
    throw new Error(why === '' ? `exit status ${String(ended.status)}` : why);
  }
  return {
    modules: listOf(fieldOf(value, 'modules')),
    types: listOf(fieldOf(value, 'types')),
    callables: listOf(fieldOf(value, 'callables')),
    ...unreadFiles(listOf(fieldOf(value, 'handBacks'))),
  };
}

export function produceDesignFacts({
  projectRoot,
  modules,
  output,
  environment,
  engine,
}: FactsRequest): Readonly<Record<string, unknown>> {
  if (output !== undefined) {
    rmSync(output, { force: true });
  }
  const files = designSourceFiles(projectRoot, modules);
  const facts = engineFacts({
    projectRoot,
    files,
    environment: environment ?? process.env,
    engine,
  });
  const bundle = {
    ...fieldsOf(facts),
    types: markPublished(listOf(fieldOf(facts, 'types')), modules),
    packages: designPackages(modules),
    depth: modelDepth({ language: 'java', projectRoot, files, environment: environment ?? {} }),
  };
  if (output !== undefined) {
    mkdirSync(path.dirname(output), { recursive: true });
    writeFileSync(output, `${JSON.stringify(bundle)}\n`);
  }
  return bundle;
}
