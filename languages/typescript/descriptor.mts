import type { ConventionDefinition } from '../../core/conventions/typed/convention-types.mts';
import { isJavascriptPolicy } from '../javascript/preset/javascript-preset.mts';
import {
  JAVASCRIPT_CONVENTIONS,
  TYPESCRIPT_CONVENTIONS,
} from './conventions/typescript-conventions.mts';
import { selectedFixers } from './fix/suggestions/selected-fixers.mts';
import { i18nRuleIds } from './preset/eslint-config/i18n/i18n-rules.mts';
import { stylingApproaches } from './preset/eslint-config/react/react-rules.mts';
import { RUNNER_NAMES, TEST_RUNNERS } from './preset/test-runner/runners.mts';
import { sourceRoots, testRoots } from './preset/layout.mts';

export const descriptor = {
  conventions: (preset: string): readonly ConventionDefinition[] =>
    preset === 'javascript' ? JAVASCRIPT_CONVENTIONS : TYPESCRIPT_CONVENTIONS,
  fixers: selectedFixers,
  spanCommands: [
    {
      command: 'typescript-structure',
      extensions: ['.ts', '.tsx', '.mts', '.cts', '.js', '.jsx', '.mjs', '.cjs'],
      input: 'list' as const,
    },
  ],
  settings: {
    i18nRuleIds,
    isJavascriptPolicy,
    runnerNames: RUNNER_NAMES,
    sourceRoots,
    stylingApproaches,
    testRoots,
    testRunners: TEST_RUNNERS,
  },
};
