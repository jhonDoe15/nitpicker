import { appendAll, lastOf } from '../../../../../../shared/lists/lists.mts';
import type TypeScript from 'typescript';
import { lazyTypeScriptApi } from '../../../../typescript-api/lazy-typescript-api.mts';

export const ts = lazyTypeScriptApi();

export function withoutParentheses(node: TypeScript.Expression): TypeScript.Expression {
  const chain = [node];
  for (const current of chain) {
    if (ts.isParenthesizedExpression(current)) {
      chain.push(current.expression);
    }
  }
  return lastOf(chain, node);
}

function isTypeParameter(type: TypeScript.Type): boolean {
  return (type.flags & ts.TypeFlags.TypeParameter) !== 0;
}

type PartCheck = {
  readonly split: (type: TypeScript.Type) => readonly TypeScript.Type[] | undefined;
  readonly accepts: (type: TypeScript.Type) => boolean;
};

export function everyResolvedPart(
  checker: TypeScript.TypeChecker,
  type: TypeScript.Type,
  { split, accepts }: PartCheck,
): boolean {
  const pending = [type];
  for (const part of pending) {
    const resolved = isTypeParameter(part) ? checker.getBaseConstraintOfType(part) : part;
    if (resolved === undefined || isTypeParameter(resolved)) {
      return false;
    }
    const parts = split(resolved);
    if (parts !== undefined) {
      appendAll(pending, parts);
    } else if (!accepts(resolved)) {
      return false;
    }
  }
  return true;
}
