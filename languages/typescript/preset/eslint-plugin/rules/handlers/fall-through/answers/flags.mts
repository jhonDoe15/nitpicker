import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { chainOf, nameOf } from '../../../typed/node-views.mts';
import {
  bare,
  definitionOf,
  isResponse,
  namedMember,
  RESPONSES,
  shownText,
  type File,
} from '../file-view.mts';
import { answerOf } from './answers.mts';

const { DefinitionType } = TSESLint.Scope;
const OPEN_CHECKS = new Set<string | undefined>([
  'headersSent',
  'writableEnded',
  'writableFinished',
  'finished',
  'sent',
]);
const SWITCHED = new Set(['true', 'false']);

function holdsResponse(file: File, object: TSESTree.Node): boolean {
  return isResponse(file, object) || RESPONSES.has(String(namedMember(object)));
}

export function isOpenCheck(file: File, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    OPEN_CHECKS.has(nameOf(node.property)) &&
    holdsResponse(file, bare(node.object))
  );
}

function negated(test: TSESTree.Node): TSESTree.Node | undefined {
  return test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!'
    ? bare(test.argument)
    : undefined;
}

export function saysAnswered(file: File, condition: TSESTree.Node, holds: boolean): boolean {
  const tests = chainOf<TSESTree.Node>(bare(condition), negated);
  const isPlain = tests.length % 2 === 1;
  return holds === isPlain && tests.slice(-1).some((test) => isOpenCheck(file, test));
}

function givenBy(statement: TSESTree.Node): TSESTree.Node | undefined {
  if (statement.type === AST_NODE_TYPES.ReturnStatement) {
    return statement.argument ?? undefined;
  }
  return statement.type === AST_NODE_TYPES.ExpressionStatement ? statement.expression : undefined;
}

function namesAnswering(file: File, block: TSESTree.BlockStatement): string[] {
  return block.body
    .flatMap((statement) => givenBy(statement) ?? [])
    .flatMap((given) => answerOf(file, given)?.name ?? []);
}

function answersBeside(file: File, { parent }: TSESTree.Node): string[] {
  if (
    parent?.type !== AST_NODE_TYPES.AssignmentExpression ||
    !SWITCHED.has(shownText(file, parent.right))
  ) {
    return [];
  }
  const block = parent.parent.parent;
  return block?.type === AST_NODE_TYPES.BlockStatement ? namesAnswering(file, block) : [];
}

export function isAnsweredFlag(file: File, node: TSESTree.Node, name: string): boolean {
  const definition = definitionOf(file, node);
  if (definition?.type !== DefinitionType.Variable) {
    return false;
  }
  const known = file.flags.get(definition.node);
  if (known !== undefined) {
    return known.has(name);
  }
  const writes = file.code
    .getDeclaredVariables(definition.node)
    .flatMap(({ references }) => references)
    .filter((reference) => reference.isWrite());
  const found = new Set(writes.flatMap(({ identifier }) => answersBeside(file, identifier)));
  file.flags.set(definition.node, found);
  return found.has(name);
}
