import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { FileContext, SourceCode } from '../../../typed/node-views.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { constDeclarator, memberName, unwrapped } from '../repeated-runs.mts';
import { sourceOf } from '../receivers/sources.mts';
import { movesMeanwhile } from '../scans/moving.mts';
import { isRepeated } from '../scans/repetition.mts';
import {
  comparisonIn,
  isConstantValue,
  itemNamed,
  itemOf,
  sidesComparison,
  type Comparison,
  type Item,
} from './comparison.mts';

type Finding = TSESLint.ReportDescriptor<'nestedLookup'>;

type Inner = {
  readonly list: TSESTree.Node;
  readonly item: Item;
  readonly body: TSESTree.Node;
  readonly skip: AST_NODE_TYPES;
};

function forOfInner(loop: TSESTree.ForOfStatement): Inner | undefined {
  const { left, right, body } = loop;
  if (left.type !== AST_NODE_TYPES.VariableDeclaration) {
    return undefined;
  }
  const item = itemOf(left.declarations[0].id);
  return item && { list: right, item, body, skip: AST_NODE_TYPES.ContinueStatement };
}

function counterOf(loop: TSESTree.ForStatement): string | undefined {
  const { init } = loop;
  const declared =
    init?.type === AST_NODE_TYPES.VariableDeclaration ? init.declarations[0] : undefined;
  return declared?.id.type === AST_NODE_TYPES.Identifier &&
    declared.init?.type === AST_NODE_TYPES.Literal &&
    declared.init.value === 0
    ? declared.id.name
    : undefined;
}

function boundedList(
  test: TSESTree.ForStatement['test'],
  counter: string,
): TSESTree.Node | undefined {
  if (test?.type !== AST_NODE_TYPES.BinaryExpression || test.operator !== '<') {
    return undefined;
  }
  const { left, right } = test;
  return left.type === AST_NODE_TYPES.Identifier &&
    left.name === counter &&
    right.type === AST_NODE_TYPES.MemberExpression &&
    memberName(right) === 'length'
    ? right.object
    : undefined;
}

function countedInner(sourceCode: SourceCode, loop: TSESTree.ForStatement): Inner | undefined {
  const counter = counterOf(loop);
  const list = counter === undefined ? undefined : boundedList(loop.test, counter);
  if (counter === undefined || list === undefined) {
    return undefined;
  }
  const element = `${sourceCode.getText(list)}[${counter}]`;
  const item = itemNamed((node) => sourceCode.getText(node) === element, counter);
  return { list, item, body: loop.body, skip: AST_NODE_TYPES.ContinueStatement };
}

function eachInner(call: TSESTree.CallExpression): Inner | undefined {
  const callee = unwrapped(call.callee);
  const [callback] = call.arguments;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    memberName(callee) !== 'forEach' ||
    !callback ||
    !isFunction(callback)
  ) {
    return undefined;
  }
  const item = itemOf(callback.params[0]);
  return (
    item && {
      list: callee.object,
      item,
      body: callback.body,
      skip: AST_NODE_TYPES.ReturnStatement,
    }
  );
}

function statementsOf(body: TSESTree.Node): readonly TSESTree.Node[] {
  return body.type === AST_NODE_TYPES.BlockStatement ? body.body : [body];
}

function isBare(node: TSESTree.Node): boolean {
  return node.type !== AST_NODE_TYPES.ReturnStatement || node.argument === null;
}

function skips(node: TSESTree.Node, skip: AST_NODE_TYPES): boolean {
  const [only, more] = statementsOf(node);
  return more === undefined && only?.type === skip && isBare(only);
}

function matched({ item, body, skip }: Inner): Comparison | undefined {
  const statements = statementsOf(body);
  const [first] = statements;
  if (first?.type !== AST_NODE_TYPES.IfStatement || first.alternate !== null) {
    return undefined;
  }
  const test = unwrapped(first.test);
  if (test.type === AST_NODE_TYPES.BinaryExpression && test.operator === '!==') {
    return skips(first.consequent, skip) ? sidesComparison(item, test.left, test.right) : undefined;
  }
  return statements.length === 1 ? comparisonIn(item, test) : undefined;
}

type Walking = TSESTree.ForOfStatement | TSESTree.ForStatement | TSESTree.CallExpression;

function innerOf(sourceCode: SourceCode, node: Walking): Inner | undefined {
  if (node.type === AST_NODE_TYPES.ForOfStatement) {
    return forOfInner(node);
  }
  if (node.type === AST_NODE_TYPES.ForStatement) {
    return countedInner(sourceCode, node);
  }
  return eachInner(node);
}

function isFileConstant(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  const held =
    value.type === AST_NODE_TYPES.Identifier ? constDeclarator(sourceCode, value) : undefined;
  return (
    held?.parent.parent.type === AST_NODE_TYPES.Program &&
    held.init !== null &&
    isConstantValue(held.init)
  );
}

export function nestedLookup(context: FileContext, node: Walking): Finding | undefined {
  const inner = innerOf(context.sourceCode, node);
  const comparison = inner && matched(inner);
  if (inner === undefined || comparison === undefined) {
    return undefined;
  }
  const list = unwrapped(inner.list);
  const source = sourceOf(context, list);
  return source &&
    isRepeated(context, node, source.boundary) &&
    !comparison.compared.every((value) => isFileConstant(context.sourceCode, value)) &&
    !movesMeanwhile(
      context.sourceCode,
      { node, boundary: source.boundary, list, method: 'for' },
      comparison,
    )
    ? {
        node,
        messageId: 'nestedLookup',
        data: { name: source.name, key: comparison.keys.join(' and ') },
      }
    : undefined;
}
