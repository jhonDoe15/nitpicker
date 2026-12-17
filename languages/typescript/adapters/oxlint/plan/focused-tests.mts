import { readFileSync } from 'node:fs';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import type { OxlintPlan } from './oxlint-shapes.mts';

export const FOCUSED_TESTS = 'vitest/no-focused-tests';

export function focusedTestSetting(setting: unknown, definition: unknown): unknown {
  const [severity, ...options] = listOf(setting);
  const defaults = fieldOf(fieldOf(definition, 'meta'), 'defaultOptions');
  return isDeepStrictEqual(options, defaults) ? [severity] : setting;
}

export function needsFocusPlugin(plan: OxlintPlan, root: string): boolean {
  return plan.groups.some(({ files, rules }) => {
    const setting = rules[FOCUSED_TESTS];
    if (setting === undefined) return false;
    if (listOf(setting).length > 1) return true;
    return files.some((file) => {
      const source = readFileSync(path.join(root, file), 'utf8');
      return /\bonly\b['"`\]]*\s*:/u.test(source);
    });
  });
}
