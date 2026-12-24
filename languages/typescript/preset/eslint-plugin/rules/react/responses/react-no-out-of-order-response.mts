import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, nameOf, type SourceCode } from '../../typed/node-views.mts';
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
  readonly setter: TSESTree.Node;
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
  for (let each = node.parent; each !== undefined && !isFunctionNode(each); each = each.parent) {
    if (each.type === AST_NODE_TYPES.CatchClause) {
      return true;
    }
  }
  return false;
}

function stateValue(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node | undefined {
  const [value] = node.type === AST_NODE_TYPES.CallExpression ? node.arguments : [];
  const isSetter =
    node.type === AST_NODE_TYPES.CallExpression &&
    setterPair(sourceCode, node.callee)?.hook === 'useState';
  return isSetter && value !== undefined && !isFunctionNode(value) ? value : undefined;
}

function setterName(setter: TSESTree.Node): string {
  return (setter.type === AST_NODE_TYPES.CallExpression && nameOf(setter.callee)) || '';
}

function decides(node: TSESTree.Node, setter: TSESTree.Node): boolean {
  return node.type !== AST_NODE_TYPES.IfStatement || leaves(node) || covers(node, setter);
}

type Shown = Known & { readonly read: TSESTree.Node; readonly setter: TSESTree.Node };
type Known = {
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
    mentions(sourceCode, value, known.answer) &&
    !mentionsOutsideAwaits(sourceCode, value, known.text)
  );
}

function isStatus(value: TSESTree.Node): boolean {
  return [value, ...descendantsOf(value)].some(
    (node) => node.type === AST_NODE_TYPES.Identifier && STATUS.has(node.name),
  );
}

function isCompared(sourceCode: SourceCode, setter: TSESTree.Node): boolean {
  const pair =
    setter.type === AST_NODE_TYPES.CallExpression
      ? setterPair(sourceCode, setter.callee)
      : undefined;
  return (pair?.state?.references ?? []).some(({ identifier }) => {
    const outer = [identifier, ...ancestorsOf(identifier)].find(
      (node) => !MEMBER_PARTS.has(node.parent?.type ?? ''),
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
    const value = stateValue(sourceCode, node);
    return (
      value !== undefined &&
      node.range[0] > read.range[0] &&
      !inCatch(node) &&
      mentionsOutsideAwaits(sourceCode, value, known.text)
    );
  });
}

function lateSetter(sourceCode: SourceCode, { fn, text }: Run): Late | undefined {
  const nodes = nodesOutsideNestedFunctions(fn).toSorted(
    (one, other) => one.range[0] - other.range[0],
  );
  const reads = nodes.flatMap((node) => {
    const reader = readerOf(sourceCode, node, text);
    return reader === undefined ? [] : [{ node, reader }];
  });
  const holdsRead = (value: TSESTree.Node) => reads.some((read) => covers(value, read.node));
  const answer = grown(
    [],
    bindingsIn(sourceCode, fn),
    (value, values) => holdsRead(value) || mentions(sourceCode, value, values),
  );
  const known = { nodes, text, answer };
  for (const setter of nodes) {
    const value = stateValue(sourceCode, setter);
    const read = reads.findLast((each) => each.node.range[0] < setter.range[1]);
    if (value === undefined || read === undefined) {
      continue;
    }
    const isShown =
      (holdsRead(value) && !mentionsOutsideAwaits(sourceCode, value, text)) ||
      showsAnswer(sourceCode, value, known);
    const isMarked = () =>
      isStatus(value) ||
      storesText(sourceCode, known, read.node) ||
      isCompared(sourceCode, setter) ||
      isGuarded(sourceCode, { ...known, read: read.node, setter }) ||
      isHeldBack(sourceCode, { fn, text }, read.node);
    if (isShown && !isMarked()) {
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
          const run = path.at(-1);
          const late =
            run === undefined || !isUnchecked(sourceCode, path)
              ? undefined
              : lateSetter(sourceCode, run);
          if (late !== undefined && !reported.has(late.setter) && !isLocked(node)) {
            reported.add(late.setter);
            context.report({
              node: late.setter,
              messageId: 'outOfOrder',
              data: { reader: late.reader, setter: setterName(late.setter) },
            });
          }
        }
      },
    };
  },
};
