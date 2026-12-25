import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { calledMember, memberName } from '../../collections/costly-forms/repeated-runs.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import {
  calleeNameOf,
  isFunction,
  unwrapped,
  type FunctionNode,
} from '../../typed/syntax-views.mts';
import { isMappedFrom, isSequenceEquality } from './aligned/aligned-lists.mts';
import { unevenSide } from './filled/uneven-sides.mts';
import { isDealtFromPool } from './pools/dealt-from-pool.mts';
import { isPlainPath } from '../support/plain-paths.mts';
import { countedLoop, indexedLists } from './positional-reads.mts';

type Pairing = { readonly node: TSESTree.Node; readonly filtered: TSESTree.Node };

const PAIRING_STEPS = new Set(['every', 'flatMap', 'forEach', 'map', 'some']);

type PairingStep = {
  readonly member: TSESTree.MemberExpression;
  readonly callback: FunctionNode;
};

function pairingStep(call: TSESTree.CallExpression): PairingStep | undefined {
  const member = calledMember(call);
  const [callback] = call.arguments;
  return member !== undefined &&
    PAIRING_STEPS.has(String(memberName(member))) &&
    callback !== undefined &&
    isFunction(callback)
    ? { member, callback }
    : undefined;
}

function isOtherList(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  [receiver, other]: readonly [TSESTree.Node, TSESTree.Node],
): boolean {
  return (
    sourceCode.getText(other) !== sourceCode.getText(receiver) &&
    !isDealtFromPool(sourceCode, receiver, other) &&
    !isMappedFrom(sourceCode, other, receiver) &&
    !isSequenceEquality(sourceCode, call, other)
  );
}

function callbackPairing(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): Pairing | undefined {
  const step = pairingStep(call);
  const index = step?.callback.params[1];
  if (step === undefined || index?.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const receiver = unwrapped(step.member.object);
  for (const other of indexedLists(sourceCode, index.name, step.callback)) {
    const filtered = unevenSide(sourceCode, { pair: [receiver, other], indexed: [other] }, call);
    if (filtered !== undefined && isOtherList(sourceCode, call, [receiver, other])) {
      return { node: call, filtered };
    }
  }
  return undefined;
}

function zipPairing(sourceCode: SourceCode, call: TSESTree.CallExpression): Pairing | undefined {
  const [first, second] = call.arguments;
  if (calleeNameOf(call.callee) !== 'zip' || first === undefined || second === undefined) {
    return undefined;
  }
  const filtered = unevenSide(sourceCode, { pair: [first, second], indexed: [] }, call);
  return filtered === undefined ? undefined : { node: call, filtered };
}

function loopPairing(sourceCode: SourceCode, loop: TSESTree.ForStatement): Pairing | undefined {
  const counted = countedLoop(loop);
  if (counted === undefined || !isPlainPath(counted.bound)) {
    return undefined;
  }
  const lists = indexedLists(sourceCode, counted.index, loop);
  const filtered = lists
    .flatMap((first, position) =>
      lists
        .slice(position + 1)
        .map((second) =>
          unevenSide(sourceCode, { pair: [first, second], indexed: [first, second] }, loop),
        ),
    )
    .find((side) => side !== undefined);
  return filtered === undefined ? undefined : { node: loop, filtered };
}

export const rule: TSESLint.RuleModule<'filteredPairing'> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Disallow pairing a filtered list by position with a list that was not filtered the same way',
    },
    schema: [],
    messages: {
      filteredPairing:
        '`{{filtered}}` leaves out entries (by a filter, or by a loop that skips some) before it is paired by position with another list that does not leave out the same ones, so after the first of them the positions no longer line up. Pair first and filter the pairs, or keep a placeholder for what is left out.',
    },
  },
  create(context) {
    const { sourceCode } = context;
    function report(pairing: Pairing | undefined): void {
      if (pairing !== undefined) {
        context.report({
          node: pairing.node,
          messageId: 'filteredPairing',
          data: { filtered: sourceCode.getText(pairing.filtered) },
        });
      }
    }
    return {
      CallExpression(call) {
        report(callbackPairing(sourceCode, call) ?? zipPairing(sourceCode, call));
      },
      ForStatement(loop) {
        report(loopPairing(sourceCode, loop));
      },
    };
  },
};
