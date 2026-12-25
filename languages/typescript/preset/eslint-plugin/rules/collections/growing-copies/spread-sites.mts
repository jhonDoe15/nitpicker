import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, variableNamed, type SourceCode } from '../../typed/node-views.mts';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';
import { memberName, outerOf } from '../costly-forms/repeated-runs.mts';
import { onlyFixedRepeats } from '../costly-forms/scans/fixed-repeats.mts';
import { isShortList } from '../costly-forms/receivers/written/short-lists.mts';
import { assignedFrom, growsEveryPass } from './regions.mts';

export type Helped = { readonly kind: 'loopArray' | 'loopObject' };

const REDUCERS = new Set(['reduce', 'reduceRight']);

export function grownProperty(
  sourceCode: SourceCode,
  spread: TSESTree.SpreadElement,
): string | undefined {
  const { argument, parent } = spread;
  if (argument.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const site = assignedFrom(parent);
  const name = sourceCode.getText(argument);
  return site !== undefined &&
    sourceCode.getText(site.left) === name &&
    growsEveryPass(sourceCode, { site, listeners: false })
    ? name
    : undefined;
}

function usesOf(
  sourceCode: SourceCode,
  fn: FunctionNode,
): readonly (TSESTree.Identifier | TSESTree.JSXIdentifier)[] {
  const declaration = fn.type === AST_NODE_TYPES.FunctionDeclaration ? fn : fn.parent;
  if (
    declaration.type !== AST_NODE_TYPES.FunctionDeclaration &&
    declaration.type !== AST_NODE_TYPES.VariableDeclarator
  ) {
    return [];
  }
  const [variable] = sourceCode.getDeclaredVariables(declaration);
  return variable?.references.map((reference) => reference.identifier) ?? [];
}

function reducingCall(
  sourceCode: SourceCode,
  use: TSESTree.Node,
): TSESTree.CallExpression | undefined {
  const call = use.parent;
  if (
    call?.type !== AST_NODE_TYPES.CallExpression ||
    call.arguments[0] !== use ||
    call.callee.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return undefined;
  }
  return REDUCERS.has(memberName(call.callee) ?? '') && !isShortList(sourceCode, call.callee.object)
    ? call
    : undefined;
}

export function namedReduceCall(
  sourceCode: SourceCode,
  fn: FunctionNode,
): TSESTree.CallExpression | undefined {
  return usesOf(sourceCode, fn)
    .map((use) => reducingCall(sourceCode, use))
    .find((call) => call !== undefined);
}

function returnedFrom(fn: FunctionNode, value: TSESTree.Node): boolean {
  const outer = outerOf(value);
  if (outer.parent === fn) {
    return fn.body === outer;
  }
  return (
    outer.parent?.type === AST_NODE_TYPES.ReturnStatement &&
    ancestorsOf(outer).find((node) => isFunction(node)) === fn
  );
}

function feedsBack(
  sourceCode: SourceCode,
  write: TSESLint.Scope.Reference,
  { uses, at }: { uses: ReadonlySet<TSESTree.Node>; at: number },
): boolean {
  const assignment = write.identifier.parent;
  if (assignment.type !== AST_NODE_TYPES.AssignmentExpression) {
    return false;
  }
  const call = assignment.right;
  return (
    call.type === AST_NODE_TYPES.CallExpression &&
    uses.has(call.callee) &&
    call.arguments[at] !== undefined &&
    sourceCode.getText(call.arguments[at]) === sourceCode.getText(assignment.left)
  );
}

function growsThroughHelper(
  sourceCode: SourceCode,
  use: TSESTree.Node,
  { uses, at }: { uses: ReadonlySet<TSESTree.Node>; at: number },
): boolean {
  const call = use.parent;
  const site = call?.type === AST_NODE_TYPES.CallExpression ? assignedFrom(call) : undefined;
  if (site?.left.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const variable = variableNamed(sourceCode, site.left);
  const writes =
    variable?.references.filter((reference) => reference.isWrite() && reference.init !== true) ??
    [];
  const declared = variable?.defs[0]?.name;
  return (
    declared !== undefined &&
    writes.every((write) => feedsBack(sourceCode, write, { uses, at })) &&
    growsEveryPass(sourceCode, { site, listeners: false }) &&
    !onlyFixedRepeats(sourceCode, site, declared)
  );
}

export function helpedCopy(
  sourceCode: SourceCode,
  spread: TSESTree.SpreadElement,
  { fn, name }: { fn: FunctionNode; name: TSESTree.Node },
): Helped | undefined {
  const container = spread.parent;
  const at = fn.params.findIndex((parameter) => parameter === name);
  if (at === -1 || !returnedFrom(fn, container)) {
    return undefined;
  }
  const uses = new Set<TSESTree.Node>(usesOf(sourceCode, fn));
  const grows = [...uses].some((use) => growsThroughHelper(sourceCode, use, { uses, at }));
  const kind = container.type === AST_NODE_TYPES.ArrayExpression ? 'loopArray' : 'loopObject';
  return grows ? { kind } : undefined;
}
