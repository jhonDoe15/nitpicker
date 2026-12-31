import { existsSync } from 'node:fs';
import path from 'node:path';
import { moduleReferencesOf } from '../../modules/module-sources.mts';
import { resolveModuleSpecifier } from '../../modules/module-resolution.mts';
import { perLayout } from '../../head-policy.mts';
import { isCollectedByRunner, runnerOf } from '../rules/runner-apis/runner-option.mts';
import { folderRelativePaths, isCollectedByNestedRunner } from './collected-elsewhere.mts';
import { TYPE_TEST_FILE } from '../../../../../shared/patterns/file-patterns.mts';

type CollectionContext = Parameters<typeof isCollectedByRunner>[0];

function collectedByRunner(context: CollectionContext): boolean {
  return (
    isCollectedByRunner(context, folderRelativePaths(context.filename)) ||
    isCollectedByNestedRunner(context.filename, context.cwd)
  );
}

const importedTests = perLayout((layout) => {
  const cache = new Map<string, ReadonlySet<string>>();
  return (context: CollectionContext): ReadonlySet<string> => {
    const key = JSON.stringify([context.cwd, runnerOf(context)]);
    const cached = cache.get(key);
    if (cached !== undefined) {
      return cached;
    }
    const files = layout
      .projectCodeFiles(context.cwd)
      .map((file) => path.resolve(context.cwd, file));
    const { cwd, options } = context;
    const entries = files.filter((filename) => collectedByRunner({ cwd, options, filename }));
    const reached = runtimeImports(entries, new Set(files));
    cache.set(key, reached);
    return reached;
  };
});

function runtimeTargets(file: string, files: ReadonlySet<string>): string[] {
  return moduleReferencesOf(file)
    .filter(({ runtime }) => runtime)
    .map(({ source }) => resolveModuleSpecifier(source, file).path)
    .filter((target): target is string => target !== undefined)
    .map((target) => path.normalize(target))
    .filter((target) => files.has(target));
}

function runtimeImports(entries: string[], files: ReadonlySet<string>): ReadonlySet<string> {
  const reached = new Set(entries);
  for (const file of reached) {
    for (const target of runtimeTargets(file, files)) {
      reached.add(target);
    }
  }
  return reached;
}

/** `followImports` is asked last, and tells whether a file that a collected one imports counts as collected. */
export function isCollected(
  context: CollectionContext,
  followImports: (filename: string) => boolean = () => true,
): boolean {
  return (
    collectedByRunner(context) ||
    (runnerOf(context) === 'vitest' && TYPE_TEST_FILE.test(context.filename)) ||
    (followImports(context.filename) &&
      existsSync(context.filename) &&
      importedTests()(context).has(path.resolve(context.filename)))
  );
}
