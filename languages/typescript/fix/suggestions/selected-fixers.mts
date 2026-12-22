import { REVIEW, SAFE } from '../../../../core/fix/engine/safety.mts';
import type { PresetRule } from '../../../../core/fix/typed/fix-types.mts';
import { codeFixes } from '../code-fixes/code-fix-rules.mts';
import { OWN_SUGGESTION_RULES } from './own-suggestion-rules.mts';
import { suggestionRules } from './suggestion-rules.mts';

const PRESETS = ['typescript', 'javascript'];

const DEAD_CODE_RULES = Object.freeze({
  exports: REVIEW,
  types: REVIEW,
  'unused-dependency': SAFE,
  files: REVIEW,
});

function listed(tool: string, entries: readonly (readonly [string, string])[]): PresetRule[] {
  return entries.map(([rule, safety]) => ({ tool, rule, safety, presets: PRESETS }));
}

export const selectedFixers: readonly PresetRule[] = [
  ...listed(
    'eslint-lint',
    OWN_SUGGESTION_RULES.map((name) => [`nitpicker/${name}`, REVIEW]),
  ),
  ...listed('eslint-lint', Object.entries(suggestionRules)),
  ...listed(
    'typescript-typecheck',
    codeFixes.flatMap(({ codes, safety }) =>
      codes.map((code): [string, string] => [`TS${String(code)}`, safety]),
    ),
  ),
  ...listed('dead-code', Object.entries(DEAD_CODE_RULES)),
];
