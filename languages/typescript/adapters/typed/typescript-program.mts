import type TypeScript from 'typescript';
import { ts } from '../../typescript-api/typescript-api.mts';
import { chainOf } from '../../../../shared/traversal.mts';
import { isTypeScriptApi } from '../../../../shared/values/boundaries/typescript-guard.mts';

export { isTypeScriptApi };

/** The API, loaded at its first use: importing a module that keeps it in a constant must not cost the load. */
export function typescriptApi(): typeof TypeScript {
  return ts;
}

export function parentOf(node: TypeScript.Node): TypeScript.Node | undefined {
  return node.parent;
}

export { chainOf };

export function childrenOf(node: TypeScript.Node): TypeScript.Node[] {
  const children: TypeScript.Node[] = [];
  typescriptApi().forEachChild(node, (child) => {
    children.push(child);
  });
  return children;
}
