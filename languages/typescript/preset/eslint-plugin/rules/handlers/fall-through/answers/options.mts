import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isIdentifierNamed } from '../../../typed/node-views.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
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
import { AT_ONCE, neededParts, type Needed } from './flags.mts';

const { DefinitionType } = TSESLint.Scope;
type Read = { readonly statement: TSESTree.Node; readonly flag: TSESTree.Node };
type Given = { readonly shown: string; readonly error: string };
type Outcome = { readonly answer: Answer; readonly works: ReadonlySet<TSESTree.Node> };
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

function isReadAfter(file: File, fn: TSESTree.Node, { statement, flag }: Read): boolean {
  const shown = shownText(file, flag);
  return subtree(fn).some(
    (node) =>
      node.range[0] >= statement.range[1] &&
      node.type === flag.type &&
      shownText(file, node) === shown,
  );
}

function isTooLateCheck(
  file: File,
  { kind, node, arm }: Branch,
  { name, weight }: Answer,
): boolean {
  if (kind !== 'if' || node.type !== AST_NODE_TYPES.IfStatement || node.consequent !== arm) {
    return false;
  }
  const fn = enclosingFunction(node);
  const own = fn?.params.some((param) => isIdentifierNamed(param, name)) === true ? fn : undefined;
  return neededParts(node.test).some((needed) => {
    const isOfObject = objectOf(needed.flag)?.type === AST_NODE_TYPES.ThisExpression;
    const isKnown = isOfObject ? own === undefined : isUnswitched(file, needed);
    const isForBoth =
      own === undefined ||
      weight !== 'refusal' ||
      isReadAfter(file, own, { statement: node, flag: needed.flag });
    return isKnown && isForBoth && isSwitchedElsewhere(file, needed);
  });
}

function mentions(node: TSESTree.Node | undefined, name: string): boolean {
  return node !== undefined && subtree(node).some((inner) => isIdentifierNamed(inner, name));
}

function dealsWith(link: TSESTree.Node, error: string): boolean {
  const { parent } = link;
  if (parent?.type === AST_NODE_TYPES.IfStatement) {
    return parent.consequent === link && mentions(parent.test, error);
  }
  return parent?.type === AST_NODE_TYPES.CatchClause && mentions(parent.param ?? undefined, error);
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

function isGivenBy(file: File, write: TSESTree.Node, given: Given): boolean {
  if (write.type === AST_NODE_TYPES.VariableDeclarator) {
    return (
      shownText(file, write.id) === given.shown && mentions(write.init ?? undefined, given.error)
    );
  }
  return (
    write.type === AST_NODE_TYPES.AssignmentExpression &&
    shownText(file, write.left) === given.shown &&
    mentions(write.right, given.error)
  );
}

function isWorkedOut(file: File, test: TSESTree.Node, error: string): boolean {
  const given = { shown: shownText(file, bare(test)), error };
  return ancestorsOf(test)
    .filter((parent) => isFunction(parent))
    .slice(0, 1)
    .some((fn) => subtree(fn).some((write) => isGivenBy(file, write, given)));
}

function staysInFailure(
  file: File,
  { node }: Branch,
  { answer: { error }, works }: Outcome,
): boolean {
  if (
    error === undefined ||
    node.type !== AST_NODE_TYPES.IfStatement ||
    !isOption(node.test, error) ||
    isWorkedOut(file, node.test, error)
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
  return isTooLateCheck(file, branch, answer) || staysInFailure(file, branch, { answer, works });
}

export function isSettling(
  file: File,
  { branch, answer }: { readonly branch: Branch; readonly answer: Answer },
  expression: TSESTree.Node,
): boolean {
  if (
    answer.channel === 'response' ||
    branch.node.type !== AST_NODE_TYPES.IfStatement ||
    expression.type !== AST_NODE_TYPES.AssignmentExpression ||
    expression.left.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return false;
  }
  const shown = shownText(file, expression.left);
  const given = shownText(file, expression.right);
  return neededParts(branch.node.test).some(
    ({ flag, value }) => shownText(file, flag) === shown && given === String(!value),
  );
}

export function isPosition(file: File, { node }: Branch, expression: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.IfStatement &&
    expression.type === AST_NODE_TYPES.UpdateExpression &&
    readsOf(file, node.test).has(shownText(file, expression.argument))
  );
}
