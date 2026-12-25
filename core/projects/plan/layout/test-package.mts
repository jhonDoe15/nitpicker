import { fieldOf } from '../../../../shared/values/readers.mts';
import type { NitpickerConfig } from '../../../../shared/values/config-types.mts';

const TEST_FOLDERS = new Set(['test', 'tests', '__tests__', 'e2e']);

export function isTestPackage(folder: string): boolean {
  return TEST_FOLDERS.has(folder.replace(/\/.*$/u, ''));
}

export function setsTestRoots(
  declared: Record<string, unknown> | undefined,
  config: NitpickerConfig | undefined,
): boolean {
  return (fieldOf(declared, 'testRoots') ?? config?.layout?.['testRoots']) !== undefined;
}
