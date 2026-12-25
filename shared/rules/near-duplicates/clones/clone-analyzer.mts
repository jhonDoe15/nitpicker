import { depthFirst } from '../../../traversal.mts';
import { KEY_MODES, keyOf } from '../../../near-duplicates/tree/keys.mts';
import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import type { NearFinding, NearPair, NearSide } from '../near-types.mts';

const CLONE_ANALYZER_MINIMUM = { lines: 5, tokens: 100, exactTokens: 50 };
const NORMALIZED_LITERALS = new Set<string | undefined>(['string', 'number', 'char']);
const PARAMETERIZABLE = 'parameterizable';
const NAME_SEPARATOR = /\.|::/u;

function isNormalizedByCloneAnalyzer(node: TreeNode): boolean {
  return (
    node.children.length === 0 &&
    (node.kind === 'name' || (node.kind === 'literal' && NORMALIZED_LITERALS.has(node.literal)))
  );
}

function hasCloneTokens(finding: NearFinding): boolean {
  return (
    finding.verdict === 'same' ||
    (finding.verdict === PARAMETERIZABLE &&
      present(finding.parameters).every(
        ({ a, b }) => isNormalizedByCloneAnalyzer(a) && isNormalizedByCloneAnalyzer(b),
      ))
  );
}

function cloneTokensMinimum([here, other]: NearPair): number {
  const left = keyOf(here.tree, KEY_MODES.own);
  const right = keyOf(other.tree, KEY_MODES.own);
  return left === right ? CLONE_ANALYZER_MINIMUM.exactTokens : CLONE_ANALYZER_MINIMUM.tokens;
}

function nameLengths({ tree }: NearSide): number[] {
  return [...depthFirst<TreeNode>(tree, ({ children }) => children)]
    .filter(({ kind }) => kind === 'name')
    .map(({ text = '' }) => text.split(NAME_SEPARATOR).length);
}

function spellNamesAlike([here, other]: NearPair): boolean {
  const lengths = nameLengths(other);
  return nameLengths(here).every((length, index) => length === lengths[index]);
}

export function isLeftToCloneAnalyzer(finding: NearFinding, pair: NearPair): boolean {
  const minimum = cloneTokensMinimum(pair);
  return (
    hasCloneTokens(finding) &&
    !finding.rewritten &&
    pair.every(
      ({ start, end, tokens }) =>
        end - start + 1 >= CLONE_ANALYZER_MINIMUM.lines && tokens >= minimum,
    ) &&
    spellNamesAlike(pair)
  );
}
