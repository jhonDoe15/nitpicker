import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { FileContext, SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';
import { calledMember, memberName, outerOf } from '../costly-forms/repeated-runs.mts';
import { isShortList } from '../costly-forms/receivers/written/short-lists.mts';
import { addsEntry } from './kept-short.mts';
import { assignedFrom, growsEveryPass } from './regions.mts';

export type Helped = { readonly kind: 'loopArray' | 'loopObject' };

const REDUCERS = new Set(['reduce', 'reduceRight']);

export function grownProperty(
  context: FileContext,
  spread: TSESTree.SpreadElement,
): string | undefined {
  const { argument, parent } = spread;
  if (argument.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const site = assignedFrom(parent);
  const name = context.sourceCode.getText(argument);
  return site !== undefined &&
    context.sourceCode.getText(site.left) === name &&
    growsEveryPass(context, { site, listeners: false })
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
  return [variable]
    .filter((declared) => declared !== undefined)
    .flatMap((declared) => declared.references)
    .map((reference) => reference.identifier);
}

function reducingCall(
  context: FileContext,
  use: TSESTree.Node,
): TSESTree.CallExpression | undefined {
  const call = use.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression || call.arguments[0] !== use) {
    return undefined;
  }
  const callee = calledMember(call);
  const reduces = callee !== undefined && REDUCERS.has(String(memberName(callee)));
  return reduces && !isShortList(context, callee.object) ? call : undefined;
}

export function namedReduceCall(
  context: FileContext,
  fn: FunctionNode,
): TSESTree.CallExpression | undefined {
  return usesOf(context.sourceCode, fn)
    .map((use) => reducingCall(context, use))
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

function fedSite(
  sourceCode: SourceCode,
  site: TSESTree.AssignmentExpression,
  helper: { uses: ReadonlySet<TSESTree.Node>; at: number },
): boolean {
  if (site.left.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const variable = variableNamed(sourceCode, site.left);
  if (variable?.defs[0] === undefined) {
    return false;
  }
  return variable.references
    .filter((reference) => reference.isWrite() && reference.init !== true)
    .every((write) => feedsBack(sourceCode, write, helper));
}

function growsThroughHelper(
  context: FileContext,
  use: TSESTree.Node,
  helper: { uses: ReadonlySet<TSESTree.Node>; at: number },
): boolean {
  const call = use.parent;
  const site = call?.type === AST_NODE_TYPES.CallExpression ? assignedFrom(call) : undefined;
  return (
    site !== undefined &&
    fedSite(context.sourceCode, site, helper) &&
    growsEveryPass(context, { site, listeners: false })
  );
}

export function helpedCopy(
  context: FileContext,
  spread: TSESTree.SpreadElement,
  { fn, name }: { fn: FunctionNode; name: TSESTree.Node },
): Helped | undefined {
  const container = spread.parent;
  const at = fn.params.findIndex((parameter) => parameter === name);
  if (at === -1 || !returnedFrom(fn, container) || !addsEntry(context.sourceCode, container)) {
    return undefined;
  }
  const uses = new Set<TSESTree.Node>(usesOf(context.sourceCode, fn));
  const grows = [...uses].some((use) => growsThroughHelper(context, use, { uses, at }));
  const kind = container.type === AST_NODE_TYPES.ArrayExpression ? 'loopArray' : 'loopObject';
  return grows ? { kind } : undefined;
}
