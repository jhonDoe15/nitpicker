import type { TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../typed/node-views.mts';
import { filteredOneSide } from '../filtered-lists.mts';
import { lengthsMatch } from '../guards/list-lengths.mts';
import { startsEmpty } from './empty-lists.mts';
import { filledFrom } from './filled-lists.mts';

type Pair = readonly [TSESTree.Node, TSESTree.Node];
type Pairing = { readonly pair: Pair; readonly indexed: readonly TSESTree.Node[] };

const AS_LONG: ReadonlySet<string> = new Set(['===', '>=']);

export function unevenSide(
  sourceCode: SourceCode,
  { pair, indexed }: Pairing,
  at: TSESTree.Node,
): TSESTree.Node | undefined {
  const [first, second] = pair;
  const ways = [
    { sides: [first, second], filled: filledFrom(sourceCode, [first, second], at) },
    { sides: [second, first], filled: filledFrom(sourceCode, [second, first], at) },
  ] as const;
  const known = ways.find(({ filled }) => filled !== undefined);
  if (known?.filled === 'fewer') {
    return lengthsMatch(sourceCode, { pair: known.sides, matching: AS_LONG }, at)
      ? undefined
      : known.sides[0];
  }
  return known !== undefined || indexed.some((list) => startsEmpty(sourceCode, list))
    ? undefined
    : filteredOneSide(sourceCode, pair, at);
}
