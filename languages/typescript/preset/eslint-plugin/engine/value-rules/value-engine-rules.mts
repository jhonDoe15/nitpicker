import type { EngineRule } from '../typed/rule-facts.mts';

function withoutJsdoc(options: readonly unknown[]): boolean {
  const [first] = options;
  return typeof first !== 'object' || first === null || !('jsdoc' in first) || first.jsdoc !== true;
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
  ['no-pattern-compiled-in-loop', {}],
  ['no-filtered-positional-pairing', {}],
  ['no-stat-per-listed-entry', {}],
  ['no-subtree-search-per-ancestor', {}],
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
];
