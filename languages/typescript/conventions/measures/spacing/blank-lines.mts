import { fieldOf } from '../../../../../shared/values/readers.mts';
import { lazyMeasure } from '../parsing/lazy-measure.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import type { blankLineVotes as BlankLineVotes } from './blank-line-votes.mts';

const PADDED = 'padded';
const COMPACT = 'compact';

const blankLineVotes: typeof BlankLineVotes = lazyMeasure(
  checkoutModuleUrl(new URL('blank-line-votes.mjs', import.meta.url)),
  'blankLineVotes',
);

export const BLANK_LINES_CONVENTION = {
  id: 'typescript.blankLines',
  label: 'Blank lines at structural boundaries',
  options: [PADDED, COMPACT],
  optionLabels: {
    padded: 'a blank line between declarations, around multi-line bindings, before control flow',
    compact: 'no blank line required',
  },
  fallback: COMPACT,
  strictMajority: true,
  files: ['**/*.{ts,mts,cts,js,mjs,cjs}'],
  scope: 'layout',
  measure: blankLineStyle,
};

export function readableSpacingLevel(conventions: object = {}): 'error' | 'off' {
  const choice = fieldOf(conventions, BLANK_LINES_CONVENTION.id) ?? BLANK_LINES_CONVENTION.fallback;
  return choice === PADDED ? 'error' : 'off';
}

function blankLineStyle(text: string, file: string): string | undefined {
  return blankLineVotes(text, file)[0];
}
