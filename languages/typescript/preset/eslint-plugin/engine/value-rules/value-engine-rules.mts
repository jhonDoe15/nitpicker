import type { EngineRule } from '../typed/rule-facts.mts';
import { untestedPairs } from '../../rules/round-trips/tested-names.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../../shared/values/readers.mts';

function isUntestedPair(value: string): boolean {
  const [root = '', earlier = '', later = ''] = listOf(parseJson(value)).map(textOf);
  return untestedPairs(root, [{ earlier: { name: earlier }, later: { name: later } }]).length > 0;
}

function withoutJsdoc(options: readonly unknown[]): boolean {
  return fieldOf(options[0], 'jsdoc') !== true;
}

export const VALUE_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['no-host-port-colon-split', {}],
  ['no-newline-only-line-split', {}],
  ['no-string-length-as-byte-count', {}],
  ['no-surrogate-splitting-cut', {}],
  ['no-truncating-pair-split', {}],
  ['no-truncating-split-limit', {}],
  ['no-whole-list-json-text', {}],
  ['no-mapped-copy-for-single-pass', {}],
  ['no-loop-invariant-copy', {}],
  ['no-accumulating-group-spread', {}],
  ['no-replacing-collection-merge', {}],
  ['no-repeated-call', {}],
  ['no-repeated-keyed-scan', {}],
  ['no-repeated-parse-per-item', {}],
  ['no-constant-lookup-in-loop', {}],
  ['no-package-lookup-per-item', {}],
  ['no-pattern-compiled-in-loop', {}],
  ['no-filtered-positional-pairing', {}],
  ['no-pair-generator-per-cell', {}],
  ['no-stat-per-listed-entry', {}],
  ['no-subtree-search-per-ancestor', {}],
  ['no-recursive-walk-per-visited-node', {}],
  ['no-read-all-before-pass', {}],
  ['no-work-before-early-exit', {}],
  ['no-incomplete-cache-key', {}],
  ['no-cache-per-inner-unit', {}],
  ['no-scan-per-call-over-fixed-collection', {}],
  ['no-per-item-cache-growth', {}],
  ['no-overlapping-typescript-programs', {}],
  ['no-depth-only-worklist', {}],
  ['no-shrinking-worklist-join', {}],
  ['no-type-lookup-per-node', {}],
  ['reusable-object-per-call', {}],
  ['no-index-bound-off-by-one', {}],
  ['no-negative-count', {}],
  ['no-nan-only-check', {}],
  ['no-boolean-flag-parameter', { supports: withoutJsdoc }],
  ['no-unhandled-url-parse', {}],
  ['no-mismatched-precondition-message', {}],
  ['no-prototype-key-access', {}],
  ['no-null-branch-fall-through', {}],
  ['no-shared-stateful-regex', {}],
  ['no-prefix-without-boundary', {}],
  ['no-unanchored-affix-replace', {}],
  ['no-inconsistent-comparator', {}],
  [
    'untested-round-trip',
    {
      facts: (_filename, _options, { root }) => ({ root }),
      conditions: { 'untested-pair': isUntestedPair },
    },
  ],
  ['no-wasted-collection-step', {}],
  ['no-costly-collection-form', {}],
  ['no-accumulating-spread', {}],
  ['no-decided-condition', { needs: 'types' }],
];
