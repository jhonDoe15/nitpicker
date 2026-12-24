import { alignTrees, type Alignment } from './align/align.mts';
import { parameterOf } from './align/state.mts';
import { namesUnlikeItems, withLikeSignatures } from './align/meaning.mts';
import { canonicalTree } from './canonical/canonical.mts';
import type { Environment } from '../processes/environment.mts';
import { searchedSets, sortedUnits } from './engine-search.mts';
import { largest, smallest } from '../lists/lists.mts';
import { inlinedTrees } from './proof/inline.mts';
import { proveSameLogic, type Proof, type ProofSide } from './proof/prove.mts';
import { attempted, idsOf, inlinedPair, pairsIn } from './search/pair-attempts.mts';
import { bagOf, createVocabulary, matchMasks } from './search/tokens.mts';
import { THRESHOLDS } from './thresholds/thresholds.mts';
import { KEY_MODES, compareText, createKeyCache, digest, keyOf } from './tree/keys.mts';
import { present, sizeOf } from './tree/nodes.mts';
import type { KeyCache, NearUnit, PreparedUnit, TreeNode } from './tree/tree-types.mts';
import { sharedRun } from './verdict/runs.mts';
import { wholeVerdict } from './verdict/whole.mts';

export type Refutation = {
  readonly units: readonly string[];
  readonly subject: string;
  readonly counterexample: string | undefined;
};

export type NearFinding = {
  readonly verdict: string;
  readonly identity: string;
  readonly templateHash: string;
  readonly units: [string, string];
  readonly template: TreeNode;
  readonly parameters: ReturnType<typeof parameterOf>[];
  readonly renames: { readonly a: TreeNode; readonly b: TreeNode }[];
  readonly sharedNodes: number;
  readonly rewritten: boolean;
  readonly run?: { readonly start: number; readonly end: number }[];
  readonly proof?: 'logic' | 'inlined';
};

export type ProveLogic = (sides: readonly [ProofSide, ProofSide]) => Proof | undefined;

export type SkippedPair = { readonly units: readonly string[]; readonly reason: string };

export type ProofOptions = {
  readonly cachedKey?: KeyCache;
  readonly refuted?: Refutation[];
  readonly proveLogic?: ProveLogic;
};

export type SearchOptions = {
  readonly refuted?: Refutation[];
  readonly changed?: Iterable<string>;
  readonly onSkipped?: (skipped: SkippedPair) => void;
  readonly proveLogic?: ProveLogic | undefined;
  readonly environment?: Environment;
  readonly withoutEngine?: 'notice' | 'javascript';
};

type Pair = readonly [PreparedUnit, PreparedUnit];
type Proving = {
  readonly cachedKey: KeyCache;
  readonly refuted: Refutation[];
  readonly proveLogic: ProveLogic;
};
type Tokenizer = (root: TreeNode) => number[];

export function prepareUnit(
  unit: NearUnit,
  tokensOf: Tokenizer = createVocabulary(),
): PreparedUnit {
  const { tree, original, rewritten } = canonicalTree(unit.tree);
  const tokens = tokensOf(tree);
  return {
    unit,
    tree,
    rewritten,
    plainKey: digest(keyOf(rewritten ? original : tree, KEY_MODES.abstract)),
    size: sizeOf(tree),
    tokens,
    bag: bagOf(tokens),
    masks: matchMasks(tokens),
  };
}

function oriented([left, right]: Pair, cachedKey: KeyCache): [PreparedUnit, PreparedUnit] {
  const order =
    compareText(cachedKey(left.tree, KEY_MODES.exact), cachedKey(right.tree, KEY_MODES.exact)) ||
    compareText(left.unit.id, right.unit.id);
  return order <= 0 ? [left, right] : [right, left];
}

function spanOf(statements: readonly TreeNode[]): { start: number; end: number } {
  return {
    start: smallest(statements.map(({ start }) => Number(start))),
    end: largest(statements.map(({ end }) => Number(end))),
  };
}

function describe(
  [first, second]: Pair,
  { verdict, alignment, cachedKey }: { verdict: string; alignment: Alignment; cachedKey: KeyCache },
): NearFinding {
  const { state, template } = alignment;
  const templateHash = digest(cachedKey(template, KEY_MODES.exact));
  const ids = [first.unit.id, second.unit.id].sort(compareText);
  return {
    verdict,
    identity: `${present(ids[0])}|${present(ids[1])}|${templateHash}`,
    templateHash,
    units: [first.unit.id, second.unit.id],
    template,
    parameters: state.holes.map(parameterOf),
    renames: state.renames.map(({ a, b }) => ({ a, b })),
    sharedNodes: state.shared,
    rewritten: (first.rewritten || second.rewritten) && first.plainKey !== second.plainKey,
    ...(alignment.statements === undefined ? {} : { run: alignment.statements.map(spanOf) }),
  };
}

function provedLogic(
  [first, second]: Pair,
  { alignment, cachedKey, refuted, proveLogic }: Proving & { alignment: Alignment },
): NearFinding | undefined {
  if (namesUnlikeItems([first.tree, second.tree])) {
    return undefined;
  }
  const proof = proveLogic([
    { unit: first.unit, tree: first.tree },
    { unit: second.unit, tree: second.tree },
  ]);
  if (proof === undefined) {
    return undefined;
  }
  if (!proof.proved) {
    const units = [first.unit.id, second.unit.id];
    refuted.push({ units, subject: proof.subject, counterexample: proof.counterexample });
    return undefined;
  }
  const finding = describe([first, second], { verdict: 'same', alignment, cachedKey });
  return { ...finding, parameters: [], renames: [], rewritten: true, proof: 'logic' };
}

function alignedPair(
  sides: Pair,
  cachedKey: KeyCache,
): { pair: Pair; trees: [TreeNode, TreeNode]; alignment: Alignment } {
  const pair = oriented(sides, cachedKey);
  const trees: [TreeNode, TreeNode] = [pair[0].tree, pair[1].tree];
  return { pair, trees, alignment: alignTrees(trees[0], trees[1], cachedKey) };
}

function provedInlined(
  sides: Pair,
  { cachedKey, refuted, proveLogic }: Proving,
): NearFinding | undefined {
  const { pair, trees, alignment } = alignedPair(sides, cachedKey);
  if (wholeVerdict(trees, alignment.state).verdict === 'same') {
    const finding = describe(pair, { verdict: 'same', alignment, cachedKey });
    return { ...finding, rewritten: true, proof: 'inlined' };
  }
  return provedLogic(pair, { alignment, cachedKey, refuted, proveLogic });
}

export function proveUnits(
  sides: Pair,
  { cachedKey = createKeyCache(), refuted = [], proveLogic = proveSameLogic }: ProofOptions = {},
): NearFinding | undefined {
  const { pair, trees, alignment } = alignedPair(sides, cachedKey);
  const whole = wholeVerdict(trees, alignment.state);
  if (whole.verdict === 'same') {
    return describe(pair, { verdict: whole.verdict, alignment, cachedKey });
  }
  const logic = provedLogic(pair, { alignment, cachedKey, refuted, proveLogic });
  if (logic !== undefined) {
    return logic;
  }
  if (whole.verdict !== undefined) {
    return describe(pair, { verdict: whole.verdict, alignment, cachedKey });
  }
  const run = sharedRun(trees, cachedKey);
  return run === undefined
    ? undefined
    : describe(pair, { verdict: 'partial-run', alignment: run, cachedKey });
}

function largeEnough(unit: PreparedUnit): PreparedUnit | undefined {
  return unit.size >= THRESHOLDS.minRunNodes ? unit : undefined;
}

function preparedSets(
  units: readonly NearUnit[],
  tokensOf: Tokenizer,
): {
  originals: PreparedUnit[];
  mixed: PreparedUnit[];
  variants: Map<string, PreparedUnit>;
} {
  const trees = inlinedTrees(units);
  const sorted = sortedUnits(units);
  const originals = sorted.map((unit) => largeEnough(prepareUnit(unit, tokensOf)));
  const variants = new Map(
    sorted.flatMap((unit): [string, PreparedUnit][] => {
      const tree = trees.get(unit.id);
      const variant =
        tree === undefined ? undefined : largeEnough(prepareUnit({ ...unit, tree }, tokensOf));
      return variant === undefined ? [] : [[unit.id, variant]];
    }),
  );
  const mixed = sorted.map((unit, index) => variants.get(unit.id) ?? originals[index]);
  return {
    originals: originals.filter((unit) => unit !== undefined),
    mixed: mixed.filter((unit) => unit !== undefined),
    variants,
  };
}

type SearchContext = {
  readonly variants: ReadonlyMap<string, PreparedUnit>;
  readonly proof: Proving;
  readonly onSkipped: (skipped: SkippedPair) => void;
};

function ignored(): undefined {
  return undefined;
}

function directFindings(
  pairs: readonly Pair[],
  { variants, proof, onSkipped }: SearchContext,
): (NearFinding | undefined)[] {
  return pairs.map((pair) =>
    attempted(pair, onSkipped, () => {
      const inlined = inlinedPair(pair, variants);
      return (
        proveUnits(pair, proof) ??
        (inlined === undefined ? undefined : provedInlined(inlined, proof))
      );
    }),
  );
}

function variantFindings(
  pairs: readonly Pair[],
  { variants, proof, onSkipped }: SearchContext,
): (NearFinding | undefined)[] {
  return pairs
    .filter((pair) => pair.some(({ unit }) => variants.has(unit.id)))
    .map((pair) => attempted(pair, onSkipped, () => provedInlined(pair, proof)));
}

type PairSets = {
  readonly variants: ReadonlyMap<string, PreparedUnit>;
  readonly pairs: Pair[];
  readonly mixedPairs: Pair[];
};

function localPairSets(
  units: readonly NearUnit[],
  changed: ReadonlySet<string> | undefined,
): PairSets {
  const { originals, mixed, variants } = preparedSets(units, createVocabulary());
  return {
    variants,
    pairs: pairsIn(originals, changed),
    mixedPairs: variants.size === 0 ? [] : pairsIn(mixed, changed),
  };
}

function pairSetsOf(units: readonly NearUnit[], options: SearchOptions): PairSets {
  const changed = options.changed === undefined ? undefined : new Set(options.changed);
  const searched = changed === undefined ? searchedSets(units, options) : undefined;
  if (searched === undefined) {
    return localPairSets(units, changed);
  }
  const { variants, originalPairs, mixedPairs } = searched;
  return { variants, pairs: originalPairs, mixedPairs: variants.size === 0 ? [] : mixedPairs };
}

export function findNearDuplicates(
  units: readonly NearUnit[],
  options: SearchOptions = {},
): NearFinding[] {
  const proof: Proving = {
    cachedKey: createKeyCache(),
    refuted: options.refuted ?? [],
    proveLogic: options.proveLogic ?? proveSameLogic,
  };
  const { variants, mixedPairs, ...found } = pairSetsOf(units, options);
  const pairs = withLikeSignatures(found.pairs);
  const seen = new Set(pairs.map(idsOf));
  const context = { variants, proof, onSkipped: options.onSkipped ?? ignored };
  return [
    ...directFindings(pairs, context),
    ...variantFindings(
      withLikeSignatures(mixedPairs).filter((pair) => !seen.has(idsOf(pair))),
      context,
    ),
  ]
    .filter((finding) => finding !== undefined)
    .sort((left, right) => compareText(left.identity, right.identity));
}
