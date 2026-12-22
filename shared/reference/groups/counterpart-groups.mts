import type { Group } from '../typed/entry-types.mts';
import { LATER_GROUPS } from './counterpart-groups-later.mts';

const EARLIER_GROUPS: readonly Group[] = [
  {
    java: 'EarlyWaitOnStartedWork',
    typescript: 'nitpicker/no-early-wait-on-started-work',
    python: 'early-wait-on-started-work',
  },
  {
    java: 'ScanPerCallOverFixedCollection',
    typescript: 'nitpicker/no-scan-per-call-over-fixed-collection',
  },
  {
    java: 'CachePerInnerUnit',
    typescript: 'nitpicker/no-cache-per-inner-unit',
  },
  {
    java: 'PerItemCacheGrowth',
    typescript: 'nitpicker/no-per-item-cache-growth',
    python: 'per-item-cache-growth',
  },
  {
    java: 'JvmHeapWithoutGoal',
    typescript: 'nitpicker/require-jvm-heap-goal',
    python: 'jvm-heap-without-goal',
  },
  {
    java: 'WholeListJsonText',
    typescript: 'nitpicker/no-whole-list-json-text',
  },
  {
    java: 'UnguardedOptionList',
    typescript: 'nitpicker/no-unguarded-option-list',
    python: 'unguarded-option-list',
  },
  {
    java: 'GrowingProcessArguments',
    typescript: 'nitpicker/no-growing-process-arguments',
    python: 'growing-process-arguments',
  },
  {
    java: 'DestroyLeavesDescendants',
    typescript: 'nitpicker/no-wrapper-only-timeout',
    python: 'wrapper-only-timeout',
  },
  {
    java: 'HeadCutErrorOutput',
    typescript: 'nitpicker/no-head-cut-error-output',
    python: 'head-cut-error-output',
  },
  {
    java: 'KeywordRegexOverSource',
    typescript: 'nitpicker/no-keyword-regex-over-source',
  },
  {
    java: 'StderrAsFailure',
    typescript: 'nitpicker/no-stderr-as-failure',
    python: 'stderr-as-failure',
  },
  {
    typescript: 'nitpicker/no-status-only-spawn-check',
    python: 'status-only-spawn-check',
  },
  {
    java: 'ConstantLookupInLoop',
    typescript: 'nitpicker/no-constant-lookup-in-loop',
    python: 'constant-lookup-in-loop',
  },
  {
    java: 'SubtreeSearchPerAncestor',
    typescript: 'nitpicker/no-subtree-search-per-ancestor',
    python: 'subtree-search-per-ancestor',
  },
  {
    java: 'RecursiveWalkPerVisitedNode',
    typescript: 'nitpicker/no-recursive-walk-per-visited-node',
  },
  {
    java: 'RepeatedCall',
    typescript: 'nitpicker/no-repeated-call',
    python: 'repeated-call',
  },
  {
    java: 'WorkBeforeEarlyExit',
    typescript: 'nitpicker/no-work-before-early-exit',
    rust: 'no-work-before-early-exit',
    python: 'work-before-early-exit',
  },
  {
    java: 'ReadAllBeforePass',
    typescript: 'nitpicker/no-read-all-before-pass',
    python: 'read-all-before-pass',
  },
  {
    java: 'StatPerListedEntry',
    typescript: 'nitpicker/no-stat-per-listed-entry',
  },
  {
    java: 'FilteredPositionalPairing',
    typescript: 'nitpicker/no-filtered-positional-pairing',
    rust: 'no-filtered-positional-pairing',
  },
  {
    java: 'ReplacingCollectionMerge',
    typescript: 'nitpicker/no-replacing-collection-merge',
    rust: 'no-replacing-collection-merge',
  },
  {
    java: 'RepeatedKeyedScan',
    typescript: 'nitpicker/no-repeated-keyed-scan',
    rust: 'no-repeated-keyed-scan',
  },
  {
    java: 'LoopInvariantCopy',
    typescript: 'nitpicker/no-loop-invariant-copy',
  },
  {
    java: 'SurrogateSplittingCut',
    typescript: 'nitpicker/no-surrogate-splitting-cut',
    go: 'go-rules/byte-cut-splits-rune',
  },
  {
    sharedConcept: 'newline-only-split',
    java: 'NewlineOnlyLineSplit',
    typescript: 'nitpicker/no-newline-only-line-split',
    go: 'go-rules/newline-only-line-split',
  },
  {
    sharedConcept: 'host-port-split',
    java: 'HostPortColonSplit',
    typescript: 'nitpicker/no-host-port-colon-split',
    python: 'host-port-colon-split',
    go: 'go-rules/host-port-colon-split',
  },
  {
    java: 'DelimitedLookupKey',
    typescript: 'nitpicker/no-ambiguous-lookup-key',
    python: 'delimited-lookup-key',
    go: 'go-rules/delimited-lookup-key',
  },
  {
    java: 'PairSplitDropsRest',
    typescript: 'nitpicker/no-truncating-pair-split',
    python: 'pair-split-drops-rest',
    go: 'go-rules/pair-split-drops-rest',
  },
  {
    java: 'SpringDataFilterInQuery',
    typescript: 'nitpicker/no-in-memory-query',
    python: 'in-memory-query',
  },
  {
    java: 'JpaMultipleCollectionFetch',
    typescript: 'nitpicker/no-multiple-collection-joins',
    python: 'multiple-collection-joins',
  },
  {
    java: 'JpaUnindexedForeignKey',
    typescript: 'nitpicker/no-unindexed-foreign-key',
    python: 'unindexed-foreign-key',
    go: 'go-rules/unindexed-foreign-key',
  },
  {
    java: 'HttpValueCase',
    typescript: 'nitpicker/no-raw-http-value',
    python: 'http-value-case',
    go: 'go-rules/http-value-case',
  },
];

export const GROUPS: readonly Group[] = [...EARLIER_GROUPS, ...LATER_GROUPS];
