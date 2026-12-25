import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, isIdentifierNamed } from '../../../typed/node-views.mts';
import { enclosingFunction, isFunction } from '../../../typed/syntax-views.mts';
import type { Branch } from '../branches.mts';
import { readsOf } from '../conditions.mts';
import {
  bare,
  calledBy,
  definitionOf,
  namedMember,
  objectOf,
  shownText,
  subtree,
  type File,
} from '../file-view.mts';
import type { Answer } from './answers.mts';

const { DefinitionType } = TSESLint.Scope;
const AT_ONCE = new Set<string | undefined>([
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

type Needed = { readonly flag: TSESTree.Node; readonly value: boolean };

function neededParts(test: TSESTree.Node, value: boolean): Needed[] {
  const flag = bare(test);
  if (flag.type === AST_NODE_TYPES.UnaryExpression && flag.operator === '!') {
    return neededParts(flag.argument, !value);
  }
  return value && flag.type === AST_NODE_TYPES.LogicalExpression && flag.operator === '&&'
    ? [flag.left, flag.right].flatMap((side) => neededParts(side, value))
    : [{ flag, value }];
}

function runsLater(write: TSESTree.Node, flag: TSESTree.Node): boolean {
  const writer = enclosingFunction(write);
  return (
    writer !== undefined &&
    writer !== enclosingFunction(flag) &&
    !AT_ONCE.has(namedMember(calledBy(writer)))
  );
}

function isSwitchedElsewhere(file: File, { flag, value }: Needed): boolean {
  const shown = shownText(file, flag);
  const definition = definitionOf(file, flag);
  return subtree(file.code.ast).some(
    (write) =>
      write.type === AST_NODE_TYPES.AssignmentExpression &&
      shownText(file, write.right) === String(!value) &&
      shownText(file, write.left) === shown &&
      definitionOf(file, write.left)?.name === definition?.name &&
      runsLater(write, flag),
  );
}

function isUnswitched(file: File, { flag, value }: Needed): boolean {
  const definition = definitionOf(file, flag);
  if (definition?.type !== DefinitionType.Variable) {
    return false;
  }
  const { init } = definition.node;
  return (
    init !== null &&
    shownText(file, init) === String(value) &&
    enclosingFunction(definition.name) !== undefined
  );
}

function isTooLateCheck(file: File, { kind, node, arm }: Branch, { name }: Answer): boolean {
  if (kind !== 'if' || node.type !== AST_NODE_TYPES.IfStatement || node.consequent !== arm) {
    return false;
  }
  const isOwn = enclosingFunction(node)?.params.some((param) => isIdentifierNamed(param, name));
  return neededParts(node.test, true).some((needed) => {
    const isOfObject = objectOf(needed.flag)?.type === AST_NODE_TYPES.ThisExpression;
    const isKnown = isOfObject ? isOwn !== true : isUnswitched(file, needed);
    return isKnown && isSwitchedElsewhere(file, needed);
  });
}

function mentions(node: TSESTree.Node | null, name: string): boolean {
  return node !== null && subtree(node).some((inner) => isIdentifierNamed(inner, name));
}

function dealsWith(link: TSESTree.Node, error: string): boolean {
  const { parent } = link;
  if (parent?.type === AST_NODE_TYPES.IfStatement) {
    return parent.consequent === link && mentions(parent.test, error);
  }
  return parent?.type === AST_NODE_TYPES.CatchClause && mentions(parent.param, error);
}

function failureAround(branch: TSESTree.Node, error: string): TSESTree.Node | undefined {
  const links = [branch, ...ancestorsOf(branch)];
  const end = links.findIndex((link) => isFunction(link));
  return links.slice(0, end).find((link) => dealsWith(link, error));
}

function isOption(test: TSESTree.Node, error: string): boolean {
  const { type } = bare(test);
  return (
    (type === AST_NODE_TYPES.Identifier || type === AST_NODE_TYPES.MemberExpression) &&
    !mentions(test, error)
  );
}

function staysInFailure(
  { node }: Branch,
  { error }: Answer,
  works: ReadonlySet<TSESTree.Node>,
): boolean {
  if (
    error === undefined ||
    node.type !== AST_NODE_TYPES.IfStatement ||
    !isOption(node.test, error)
  ) {
    return false;
  }
  const failure = failureAround(node, error);
  return failure !== undefined && [...works].every((work) => ancestorsOf(work).includes(failure));
}

export function isOptional(
  file: File,
  { branch, answer }: { readonly branch: Branch; readonly answer: Answer },
  works: ReadonlySet<TSESTree.Node>,
): boolean {
  return isTooLateCheck(file, branch, answer) || staysInFailure(branch, answer, works);
}

export function isPosition(file: File, { node }: Branch, expression: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.IfStatement &&
    expression.type === AST_NODE_TYPES.UpdateExpression &&
    readsOf(file, node.test).has(shownText(file, expression.argument))
  );
}
