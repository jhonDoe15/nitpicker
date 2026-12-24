import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { typeServices, type Context } from '../../security/security-values.mts';
import { declaringPackage } from '../../support/io/packages/declaring-package.mts';
import { isBuilderPackage } from '../../support/io/packages/packages.mts';
import { contains, nameOf } from '../../typed/node-views.mts';
import { enclosingFunction } from '../../typed/syntax-views.mts';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import { chainFrom, executionOf, outerCalls, storedIn, type Call } from './chain-execution.mts';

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

function isFolded(call: Call): boolean {
  const top = lastOf(chainFrom(call), call);
  const fn = enclosingFunction(top);
  const results = top.parent === fn || top.parent?.type === AST_NODE_TYPES.ReturnStatement;
  const host = fn?.parent;
  return (
    results &&
    host?.type === AST_NODE_TYPES.CallExpression &&
    host.callee.type === AST_NODE_TYPES.MemberExpression &&
    FOLDS.has(nameOf(host.callee.property))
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
    isFolded(call) || onlyExtended(call, context) || executionOf(call, context) === 'unexecuted'
  );
}
