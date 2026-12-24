import assert from 'node:assert/strict';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { chainOf, depthFirst } from '../../../../../shared/traversal.mts';
import { syntaxChildren as untypedSyntaxChildren } from '../../syntax/children.mts';

const api = typescriptApi();

export { chainOf, depthFirst };

export function chainEnd<Item extends object>(
  start: Item,
  next: (item: Item) => Item | undefined,
): Item {
  return chainOf(start, next).reduce((_, item) => item, start);
}

export const syntaxChildren: (node: TypeScript.Node) => TypeScript.Node[] = untypedSyntaxChildren;

function apiResult(name: string, node: TypeScript.Node): unknown {
  const method: unknown = Reflect.get(api, name);
  assert.ok(typeof method === 'function');
  return Reflect.apply(method, api, [node]);
}

function combinedModifierFlags(node: TypeScript.Node): number {
  return Number(apiResult('getCombinedModifierFlags', node));
}

function effectiveModifierFlags(node: TypeScript.Node): number {
  return Number(apiResult('getEffectiveModifierFlags', node));
}

function isNodeValue(value: unknown): value is TypeScript.Node {
  return typeof value === 'object' && value !== null && 'kind' in value;
}

function effectiveTypeAnnotation(node: TypeScript.Node): TypeScript.TypeNode | undefined {
  const result = apiResult('getEffectiveTypeAnnotationNode', node);
  return isNodeValue(result) && api.isTypeNode(result) ? result : undefined;
}

export const ts = {
  ...api,
  getCombinedModifierFlags: combinedModifierFlags,
  getEffectiveModifierFlags: effectiveModifierFlags,
  getEffectiveTypeAnnotationNode: effectiveTypeAnnotation,
};
