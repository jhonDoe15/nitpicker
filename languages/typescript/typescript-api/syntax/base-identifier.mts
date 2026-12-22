import type TypeScript from 'typescript';
import { lazyTypeScriptApi } from '../lazy-typescript-api.mts';

const ts = lazyTypeScriptApi();

export function baseIdentifier(node: TypeScript.Node): TypeScript.Identifier | undefined {
  const chain = [node];
  for (const current of chain) {
    if (ts.isPropertyAccessExpression(current) || ts.isCallExpression(current)) {
      chain.push(current.expression);
    }
  }
  const base = chain.at(-1);
  return base !== undefined && ts.isIdentifier(base) ? base : undefined;
}
