import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { descendantsOf, isFunctionNode, nodesOutsideNestedFunctions } from '../react-effects.mts';
import { setterPair } from '../support/state-pairs.mts';
import { isHandledElsewhere, readerOf } from './requests.mts';
import { covers, isHeldBack, leaves, mayHaveChanged, testOf } from './staleness.mts';
import { functionBehind, isLocked, runsOf, textHandler } from './text-handlers.mts';
import {
  bindingsIn,
  grown,
  mentions,
  mentionsOutsideAwaits,
  type Run,
  type Values,
} from './value-flow.mts';

type Late = {
  readonly setter: TSESTree.CallExpression;
  readonly reader: string;
};

const STATUS = new Set(['ok', 'status', 'headers']);
const EQUALITY = new Set(['===', '!==', '==', '!=']);
const MEMBER_PARTS = new Set<string>([
  AST_NODE_TYPES.MemberExpression,
  AST_NODE_TYPES.ChainExpression,
  AST_NODE_TYPES.TSNonNullExpression,
]);

function inCatch(node: TSESTree.Node): boolean {
  const around = ancestorsOf(node);
  const end = around.findIndex(isFunctionNode);
  return around.slice(0, end).some((each) => each.type === AST_NODE_TYPES.CatchClause);
}

type Stored = { readonly setter: TSESTree.CallExpression; readonly value: TSESTree.Node };

function storedState(sourceCode: SourceCode, node: TSESTree.Node): Stored | undefined {
  if (
    node.type !== AST_NODE_TYPES.CallExpression ||
    setterPair(sourceCode, node.callee)?.hook !== 'useState'
  ) {
    return undefined;
  }
  const [value] = node.arguments;
  return value === undefined || isFunctionNode(value) ? undefined : { setter: node, value };
}

function decides(node: TSESTree.Node, setter: TSESTree.Node): boolean {
  return node.type !== AST_NODE_TYPES.IfStatement || leaves(node) || covers(node, setter);
}

type Shown = Known & { readonly read: TSESTree.Node; readonly setter: TSESTree.CallExpression };
type Known = {
  readonly fn: Run['fn'];
  readonly reads: readonly { readonly node: TSESTree.Node; readonly reader: string }[];
  readonly nodes: readonly TSESTree.Node[];
  readonly text: Values;
  readonly answer: Values;
};

function isGuarded(sourceCode: SourceCode, shown: Shown): boolean {
  const { nodes, read, setter } = shown;
  return nodes.some((node) => {
    const test = testOf(node);
    if (test === undefined || inCatch(node) || node.range[0] > setter.range[1]) {
      return false;
    }
    const isLater = node.range[0] > read.range[0];
    return isLater && decides(node, setter) && mayHaveChanged(sourceCode, test, shown);
  });
}

function showsAnswer(sourceCode: SourceCode, value: TSESTree.Node, known: Known): boolean {
  return (
    (holdsRead(value, known.reads) || mentions(sourceCode, value, known.answer)) &&
    !mentionsOutsideAwaits(sourceCode, value, known.text)
  );
}

function isStatus(value: TSESTree.Node): boolean {
  return [value, ...descendantsOf(value)].some(
    (node) => node.type === AST_NODE_TYPES.Identifier && STATUS.has(node.name),
  );
}

function isMemberPart(node: TSESTree.Node | undefined): boolean {
  return node !== undefined && MEMBER_PARTS.has(node.type);
}

function isCompared(sourceCode: SourceCode, setter: TSESTree.CallExpression): boolean {
  const pair = setterPair(sourceCode, setter.callee);
  return (pair?.state?.references ?? []).some(({ identifier }) => {
    const outer = [identifier, ...ancestorsOf(identifier)].find(
      (node) => !isMemberPart(node.parent),
    );
    const parent = outer?.parent;
    return (
      parent?.type === AST_NODE_TYPES.BinaryExpression &&
      EQUALITY.has(parent.operator) &&
      [parent.left, parent.right].every((side) => side.type !== AST_NODE_TYPES.Literal)
    );
  });
}

function storesText(sourceCode: SourceCode, known: Known, read: TSESTree.Node): boolean {
  return known.nodes.some((node) => {
    const stored = storedState(sourceCode, node);
    return (
      stored !== undefined &&
      node.range[0] > read.range[0] &&
      !inCatch(node) &&
      mentionsOutsideAwaits(sourceCode, stored.value, known.text)
    );
  });
}

function isMarked(sourceCode: SourceCode, value: TSESTree.Node, shown: Shown): boolean {
  const { read, setter } = shown;
  return (
    isStatus(value) ||
    storesText(sourceCode, shown, read) ||
    isCompared(sourceCode, setter) ||
    isGuarded(sourceCode, shown) ||
    isHeldBack(sourceCode, shown, read)
  );
}

function holdsRead(value: TSESTree.Node, reads: Known['reads']): boolean {
  return reads.some((read) => covers(value, read.node));
}

function knownIn(sourceCode: SourceCode, { fn, text }: Run): Known {
  const nodes = nodesOutsideNestedFunctions(fn).toSorted(
    (one, other) => one.range[0] - other.range[0],
  );
  const reads = nodes.flatMap((node) => {
    const reader = readerOf(sourceCode, node, text);
    return reader === undefined ? [] : [{ node, reader }];
  });
  const answer = grown(
    [],
    bindingsIn(sourceCode, fn),
    (value, values) => holdsRead(value, reads) || mentions(sourceCode, value, values),
  );
  return { fn, nodes, reads, text, answer };
}

function lateSetter(sourceCode: SourceCode, run: Run): Late | undefined {
  const known = knownIn(sourceCode, run);
  const states = known.nodes.flatMap((node) => storedState(sourceCode, node) ?? []);
  for (const { setter, value } of states) {
    const read = known.reads.findLast((each) => each.node.range[0] < setter.range[1]);
    if (
      read !== undefined &&
      showsAnswer(sourceCode, value, known) &&
      !isMarked(sourceCode, value, { ...known, read: read.node, setter })
    ) {
      return { setter, reader: read.reader };
    }
  }
  return undefined;
}

function isUnchecked(sourceCode: SourceCode, path: readonly Run[]): boolean {
  return path.every((run, index) => {
    const call = path[index + 1]?.call;
    return (
      !isHandledElsewhere(sourceCode, run.fn) &&
      (call === undefined || !isHeldBack(sourceCode, run, call))
    );
  });
}

function lateAnswer(sourceCode: SourceCode, path: readonly Run[]) {
  const run = path.at(-1);
  return run === undefined || !isUnchecked(sourceCode, path)
    ? undefined
    : lateSetter(sourceCode, run);
}

export const rule: TSESLint.RuleModule<'outOfOrder'> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Disallow showing the answer of a request started on each change without checking that ' +
        'it is still the latest one',
    },
    schema: [],
    messages: {
      outOfOrder:
        'Each change starts another `{{reader}}`, and answers can arrive in another order than ' +
        'they were asked for: when an older one comes last, `{{setter}}` shows results for an ' +
        'earlier value. Drop answers that are not for the latest value: abort the previous ' +
        'request, or compare a request number kept in a ref before `{{setter}}`.',
    },
  },
  create(context) {
    const { sourceCode } = context;
    const reported = new Set<TSESTree.Node>();
    return {
      JSXAttribute(node: TSESTree.JSXAttribute) {
        const expression = textHandler(node);
        const handler =
          expression === undefined ? undefined : functionBehind(sourceCode, expression);
        const paths = handler === undefined ? [] : runsOf(sourceCode, handler);
        for (const path of paths) {
          const late = lateAnswer(sourceCode, path);
          if (late !== undefined && !reported.has(late.setter) && !isLocked(node)) {
            reported.add(late.setter);
            context.report({
              node: late.setter,
              messageId: 'outOfOrder',
              data: { reader: late.reader, setter: nameOf(late.setter.callee) },
            });
          }
        }
      },
    };
  },
};
