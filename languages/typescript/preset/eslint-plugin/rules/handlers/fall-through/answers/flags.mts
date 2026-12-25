import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import {
  bare,
  definitionOf,
  isNullish,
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
export const AT_ONCE: ReadonlySet<string | undefined> = new Set([
  'forEach',
  'map',
  'filter',
  'some',
  'every',
  'find',
  'reduce',
  'flatMap',
  'each',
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

export type Needed = { readonly flag: TSESTree.Node; readonly value: boolean };

export function neededParts(test: TSESTree.Node): Needed[] {
  const needed: Needed[] = [];
  const pending: Needed[] = [{ flag: test, value: true }];
  for (const { flag: part, value } of pending) {
    const flag = bare(part);
    if (flag.type === AST_NODE_TYPES.UnaryExpression && flag.operator === '!') {
      pending.push({ flag: flag.argument, value: !value });
    } else if (value && flag.type === AST_NODE_TYPES.LogicalExpression && flag.operator === '&&') {
      pending.push({ flag: flag.left, value }, { flag: flag.right, value });
    } else {
      needed.push({ flag, value });
    }
  }
  return needed;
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

function isAskedBy(file: File, block: TSESTree.Node | undefined, flag: TSESTree.Node): boolean {
  const holder = block?.parent;
  const variable = definitionOf(file, flag)?.node;
  return (
    holder?.type === AST_NODE_TYPES.IfStatement &&
    holder.consequent === block &&
    neededParts(holder.test).some(
      (part) => part.value && definitionOf(file, part.flag)?.node === variable,
    )
  );
}

function answersBeside(file: File, flag: TSESTree.Node): string[] {
  const { parent } = flag;
  if (parent?.type !== AST_NODE_TYPES.AssignmentExpression) {
    return [];
  }
  const block = parent.parent.parent;
  const isSwitch =
    SWITCHED.has(shownText(file, parent.right)) ||
    (isNullish(parent.right) && isAskedBy(file, block, flag));
  if (!isSwitch) {
    return [];
  }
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
