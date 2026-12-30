import { followedHelpers } from '../../../../shared/conventions/evidence/followed-calls.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { startEngineEvidence } from './engine/engine-evidence.mts';

const DEFAULT_ASSERTION_FUNCTIONS = ['expect', 'assert', 'expectTypeOf', 'assertType'];

export const ASSERTION_HELPERS_CONVENTION = {
  id: 'typescript.assertionHelpers',
  label: 'Assertion helpers',
  kind: 'names',
  fallback: [],
  minFiles: 3,
  files: ['**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}'],
  scope: 'test-code',
  sampleLimit: 1000,
  evidence: { name: 'assertion-helpers', read: startEngineEvidence },
  measure: (_text: string, _file: string, evidence: readonly string[] = []): readonly string[] =>
    evidence,
  choose: followedHelpers,
};

export function assertionFunctionNames(conventions: object = {}): string[] {
  return [
    ...DEFAULT_ASSERTION_FUNCTIONS,
    ...textsOf(fieldOf(conventions, ASSERTION_HELPERS_CONVENTION.id)),
  ];
}
