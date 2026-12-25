import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { Layout } from '../../typed/head-policy.mts';
import { readHeadPolicy } from '../../../preset/head-policy.mts';
import { projectTestRunner } from '../typed/runner-tools.mts';
import type { TestOptions } from '../typed/runner-types.mts';

function knowsRunnableTests(options: TestOptions): boolean {
  return (
    fieldOf(fieldOf(readHeadPolicy().tools, 'tests'), 'testFiles') !== undefined ||
    projectTestRunner(options).runner === 'vitest'
  );
}

export function projectTestFiles(
  options: TestOptions,
  layout: Layout,
  files: readonly string[],
): string[] {
  const isTest = knowsRunnableTests(options) ? layout.isRunnableTestFile : layout.isTestFile;
  return files.filter(isTest);
}

export function hasProjectTests(
  options: TestOptions,
  layout: Layout,
  files: readonly string[],
): boolean {
  return projectTestFiles(options, layout, files).length > 0;
}
