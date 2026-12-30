import path from 'node:path';
import { resolveLayoutFor } from '../../layout.mts';
import type { LayoutPolicy, PolicyLayout } from '../../typed/layout-types.mts';

const PROJECT = '$PROJECT';
const OTHER_ROOTS = ['packages/a', './', '.'];
const FIXTURE_NAMES = ['', 'orders/a.ts', 'b+(c)'];

function absolute(file: string): string {
  return file.replace(PROJECT, () => process.cwd());
}

/** The layout's lists and settings, by the names the engine's test gives them. */
export function layoutLists(policy: LayoutPolicy): Record<string, unknown> {
  const layout = resolveLayoutFor(policy);
  return {
    ...Object.fromEntries(
      Object.entries(layout).filter(
        ([name, value]) => typeof value !== 'function' && isShared(name),
      ),
    ),
    excludePattern: layout.excludePattern ?? null,
    generatedFilePattern: layout.generatedFilePattern ?? null,
  };
}

function isShared(name: string): boolean {
  return !['duplicateSkippedFolders', 'typescriptProject', 'typescriptSettings'].includes(name);
}

function verdicts(layout: PolicyLayout, file: string): readonly boolean[] {
  return [
    layout.isExcluded(file),
    layout.isGeneratedPath(file),
    layout.isFixturePath(file),
    layout.isTestPath(file),
    layout.isTestFile(file),
    layout.isRunnerTestFile(file),
    layout.isRunnableTestFile(file),
    layout.isSourceFile(file),
    layout.isEndToEndTest(file),
    ...OTHER_ROOTS.map((root) => layout.isSourceUnderRoot(file, root)),
    ...FIXTURE_NAMES.map((name) => layout.isTestFixture(file, name)),
  ];
}

/** What the layout says about each path, one line per path. `$PROJECT` stands for the project's folder. */
export function layoutAnswers(policy: LayoutPolicy, files: readonly string[]): string[] {
  const layout = resolveLayoutFor(policy);
  return files.map((written) => {
    const file = path.sep === '/' ? absolute(written) : written;
    const bits = verdicts(layout, file).map((verdict) => (verdict ? '1' : '0'));
    return [bits.join(''), layout.sourceRootOf(file) ?? '-', layout.sourcePathOf(file) ?? '-'].join(
      ' ',
    );
  });
}
