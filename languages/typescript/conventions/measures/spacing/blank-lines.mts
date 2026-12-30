import { fieldOf } from '../../../../../shared/values/readers.mts';
import { startEngineEvidence } from '../engine/engine-evidence.mts';

const PADDED = 'padded';
const COMPACT = 'compact';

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
  evidence: { name: 'blank-lines', read: startEngineEvidence },
  measure: (_text: string, _file: string, evidence: readonly string[] = []): string | undefined =>
    evidence[0],
};

export function readableSpacingLevel(conventions: object = {}): 'error' | 'off' {
  const choice = fieldOf(conventions, BLANK_LINES_CONVENTION.id) ?? BLANK_LINES_CONVENTION.fallback;
  return choice === PADDED ? 'error' : 'off';
}
