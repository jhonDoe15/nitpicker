import { appendAll, lastOf } from '../../../../../../shared/lists/lists.mts';
import type TypeScript from 'typescript';
import { parentOf } from '../../../../adapters/typed/typescript-program.mts';
import { lazyTypeScriptApi as untypedLazyTypeScriptApi } from '../../../../typescript-api/lazy-typescript-api.mts';

const lazyTypeScriptApi: () => typeof TypeScript = untypedLazyTypeScriptApi;

export const ts = lazyTypeScriptApi();

export function variableNames(statement: TypeScript.VariableStatement): string[] {
  return statement.declarationList.declarations
    .map(({ name }) => name)
    .filter(ts.isIdentifier)
    .map(({ text }) => text);
}

export { parentOf };

export function aliasedSymbolAt(
  checker: TypeScript.TypeChecker,
  node: TypeScript.Node,
): TypeScript.Symbol | undefined {
  const symbol = checker.getSymbolAtLocation(node);
  return symbol !== undefined && (symbol.flags & ts.SymbolFlags.Alias) !== 0
    ? checker.getAliasedSymbol(symbol)
    : symbol;
}

export function declarationsOf(
  symbol: TypeScript.Symbol | undefined,
): readonly TypeScript.Declaration[] {
  return symbol?.declarations ?? [];
}

export function isType(value: unknown): value is TypeScript.Type {
  return typeof value === 'object' && value !== null && 'flags' in value && 'getSymbol' in value;
}

export function isReference(type: TypeScript.Type): type is TypeScript.TypeReference {
  return (
    'objectFlags' in type &&
    typeof type.objectFlags === 'number' &&
    (type.objectFlags & ts.ObjectFlags.Reference) !== 0
  );
}

export function withoutParentheses(node: TypeScript.Expression): TypeScript.Expression {
  const chain = [node];
  for (const current of chain) {
    if (ts.isParenthesizedExpression(current)) {
      chain.push(current.expression);
    }
  }
  return lastOf(chain, node);
}

export function ancestorsOf(node: TypeScript.Node): TypeScript.Node[] {
  const chain = [node];
  for (const current of chain) {
    const parent = parentOf(current);
    if (parent !== undefined) {
      chain.push(parent);
    }
  }
  return chain.slice(1);
}

export function descendantsOf(root: TypeScript.Node): TypeScript.Node[] {
  const found = [root];
  for (const node of found) {
    node.forEachChild((child) => {
      found.push(child);
    });
  }
  return found.toSorted((first, second) => first.pos - second.pos);
}

export function untypedExpression(expression: TypeScript.Expression): TypeScript.Expression;
export function untypedExpression(expression: TypeScript.Node): TypeScript.Node;
export function untypedExpression(expression: TypeScript.Node): TypeScript.Node {
  const chain = [expression];
  for (const current of chain) {
    if (
      ts.isParenthesizedExpression(current) ||
      ts.isAsExpression(current) ||
      ts.isSatisfiesExpression(current) ||
      ts.isNonNullExpression(current) ||
      ts.isTypeAssertionExpression(current)
    ) {
      chain.push(current.expression);
    }
  }
  return lastOf(chain, expression);
}

function wrappedExpression(expression: TypeScript.Expression): TypeScript.Expression | undefined {
  return ts.isParenthesizedExpression(expression) ||
    ts.isNonNullExpression(expression) ||
    ts.isAsExpression(expression) ||
    ts.isAwaitExpression(expression)
    ? expression.expression
    : undefined;
}

export function innermostExpression(
  expression: TypeScript.Expression,
  inner: (current: TypeScript.Expression) => TypeScript.Expression | undefined,
): TypeScript.Expression {
  const chain = [expression];
  for (const current of chain) {
    const next = wrappedExpression(current) ?? inner(current);
    if (next !== undefined) {
      chain.push(next);
    }
  }
  return lastOf(chain, expression);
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
