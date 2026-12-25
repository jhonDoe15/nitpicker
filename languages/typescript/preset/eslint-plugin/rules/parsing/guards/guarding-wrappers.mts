import type TypeScript from 'typescript';
import { descendants } from '../../../../../conventions/measures/typescript-syntax.mts';
import { functionInScope, type ImportedFunction } from '../../analysis/imported/declarations.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { ts } from '../../typed/typescript-views.mts';

const MAX_WRAPPERS = 3;

function catches(statement: TypeScript.TryStatement): boolean {
  const handler = statement.catchClause;
  return handler !== undefined && !descendants(ts, handler.block).some(ts.isThrowStatement);
}

function runsInTry(call: TypeScript.Node): boolean {
  const climbed = chainOf<TypeScript.Node>(call, ({ parent }) =>
    ts.isFunctionLike(parent) ? undefined : parent,
  );
  return climbed.some(
    (node) =>
      ts.isTryStatement(node.parent) && node.parent.tryBlock === node && catches(node.parent),
  );
}

type Passed = { readonly target: ImportedFunction; readonly index: number };

function passedOn(use: TypeScript.Identifier, file: string): Passed | undefined {
  const call = use.parent;
  if (!(ts.isCallExpression(call) && ts.isIdentifier(call.expression))) {
    return undefined;
  }
  const index = call.arguments.indexOf(use);
  const target = functionInScope(use.getSourceFile(), file, call.expression.text);
  return index >= 0 && target !== undefined ? { target, index } : undefined;
}

function isGuardedCall(use: TypeScript.Identifier): boolean {
  return ts.isCallExpression(use.parent) && use.parent.expression === use && runsInTry(use.parent);
}

function usesOf({ target, index }: Passed): readonly TypeScript.Identifier[] {
  const { body, parameters } = target.declaration;
  const parameter = parameters[index]?.name;
  return body === undefined || parameter === undefined || !ts.isIdentifier(parameter)
    ? []
    : descendants(ts, body)
        .filter(ts.isIdentifier)
        .filter((node) => node.text === parameter.text);
}

function forwardedCalls(passed: Passed): readonly Passed[] | undefined {
  const uses = usesOf(passed);
  const open = uses.filter((use) => !isGuardedCall(use));
  const forwarded = open.flatMap((use) => passedOn(use, passed.target.file) ?? []);
  return uses.length > 0 && forwarded.length === open.length ? forwarded : undefined;
}

export function guardsCallback(wrapper: ImportedFunction, index: number): boolean {
  const pending = [{ passed: { target: wrapper, index }, depth: 0 }];
  for (const { passed, depth } of pending) {
    const forwarded = depth < MAX_WRAPPERS ? forwardedCalls(passed) : undefined;
    if (forwarded === undefined) {
      return false;
    }
    appendAll(
      pending,
      forwarded.map((next) => ({ passed: next, depth: depth + 1 })),
    );
  }
  return true;
}
