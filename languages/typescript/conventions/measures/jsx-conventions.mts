import type {
  ChoiceDefinition,
  Chooser,
  ChosenOptions,
} from '../typed/prettier-convention-types.mts';
import { startEngineEvidence } from './engine/engine-evidence.mts';

const DOUBLE = 'double';
const SINGLE = 'single';
const NEW_LINE = 'newLine';
const SAME_LINE = 'sameLine';

const JSX_FILES = ['**/*.{tsx,jsx}'];

function mayHoldJsx(text: string): boolean {
  return text.includes('<');
}

function followedOption(
  _text: string,
  _file: string,
  evidence: readonly string[] = [],
): string | undefined {
  return evidence[0];
}

export const JSX_CONVENTIONS: readonly ChoiceDefinition[] = [
  {
    id: 'prettier.jsxQuotes',
    label: 'JSX attribute quotes',
    options: [DOUBLE, SINGLE],
    optionLabels: { double: 'double ("")', single: "single ('')" },
    fallback: DOUBLE,
    files: JSX_FILES,
    scope: 'layout',
    evidence: { name: 'jsx-quotes', read: startEngineEvidence, mayHold: mayHoldJsx },
    measure: followedOption,
  },
  {
    id: 'prettier.bracketSameLine',
    label: 'JSX closing bracket',
    options: [NEW_LINE, SAME_LINE],
    optionLabels: { newLine: 'on its own line', sameLine: 'after the last attribute' },
    fallback: NEW_LINE,
    files: JSX_FILES,
    scope: 'layout',
    evidence: { name: 'jsx-brackets', read: startEngineEvidence, mayHold: mayHoldJsx },
    measure: followedOption,
  },
];

export function jsxConventionOptions(chosen: Chooser): ChosenOptions {
  return {
    ...chosen('prettier.jsxQuotes', (value) => ({ jsxSingleQuote: value === SINGLE })),
    ...chosen('prettier.bracketSameLine', (value) => ({ bracketSameLine: value === SAME_LINE })),
  };
}
