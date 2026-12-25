import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { typeServices, type Context } from '../../security/security-values.mts';
import { declaringPackage } from '../../support/io/packages/declaring-package.mts';
import { isBuilderPackage } from '../../support/io/packages/packages.mts';
import { nameOf } from '../../typed/node-views.mts';
import { contains } from '../../analysis/ancestry/ancestry.mts';
import { calleeName, enclosingFunction } from '../../typed/syntax-views.mts';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import { chainFrom, executionOf, outerCalls, storedIn, type Call } from './chain-execution.mts';

type MethodCall = TSESTree.CallExpression & { readonly callee: TSESTree.MemberExpression };
type CallbackHost = { readonly host: MethodCall; readonly async: boolean };

const FOLDS = new Set<string | undefined>(['reduce', 'reduceRight']);

export function isQueryBuilder(checker: TypeScript.TypeChecker, type: TypeScript.Type): boolean {
  const apparent = checker.getApparentType(type);
  const then = apparent.getProperty('then');
  return (
    then !== undefined &&
    [then, apparent.getSymbol()]
      .flatMap((symbol) => symbol?.declarations?.slice(0, 1) ?? [])
      .some((declaration) => isBuilderPackage(declaringPackage(declaration.getSourceFile()) ?? ''))
  );
}

function givesBuilder(call: Call, context: Context): boolean {
  const services = typeServices(context);
  return (
    services !== undefined &&
    isQueryBuilder(services.program.getTypeChecker(), services.getTypeAtLocation(call))
  );
}

function isMethodCall(node: TSESTree.Node | undefined): node is MethodCall {
  return (
    node?.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression
  );
}

function callbackHost(call: Call): CallbackHost | undefined {
  const top = lastOf(chainFrom(call), call);
  const fn = enclosingFunction(top);
  const results = top.parent === fn || top.parent?.type === AST_NODE_TYPES.ReturnStatement;
  const host = fn?.parent;
  return results && isMethodCall(host) ? { host, async: fn?.async === true } : undefined;
}

function isFolded(call: Call): boolean {
  return FOLDS.has(nameOf(callbackHost(call)?.host.callee.property));
}

function isMeasured(read: TSESTree.Node): boolean {
  const { parent } = read;
  return parent?.type === AST_NODE_TYPES.MemberExpression && calleeName(parent) === 'length';
}

function isNeverRun(call: Call, context: Context): boolean {
  const found = callbackHost(call);
  if (found === undefined || found.async) {
    return false;
  }
  const { host } = found;
  const top = lastOf(chainFrom(host), host);
  const reads = storedIn(host, context)?.references.filter((reference) => reference.isRead());
  return (
    top.parent?.type === AST_NODE_TYPES.ExpressionStatement ||
    reads?.every(({ identifier }) => isMeasured(identifier)) === true
  );
}

function onlyExtended(call: Call, context: Context): boolean {
  const reads = (storedIn(call, context)?.references ?? [])
    .filter((reference) => reference.isRead())
    .map(({ identifier }) => identifier);
  return (
    reads.some((read) => contains(call, read)) ||
    (reads.length > 0 &&
      reads.every((read) => read.parent.type === AST_NODE_TYPES.MemberExpression) &&
      reads.every((read) => outerCalls(read).length > 0))
  );
}

export function onlyBuildsQuery(call: Call, context: Context): boolean {
  if (!givesBuilder(call, context)) {
    return false;
  }
  return (
    isFolded(call) ||
    isNeverRun(call, context) ||
    onlyExtended(call, context) ||
    executionOf(call, context) === 'unexecuted'
  );
}
