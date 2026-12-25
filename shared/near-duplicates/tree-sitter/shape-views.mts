import type { Node } from 'web-tree-sitter';
import { statementsOf as statementsOfUntyped, listOf as listOfUntyped } from '../unit-parts.mts';
import type { Converted, ShapeNode } from './shape-types.mts';

type RawConverter = { readonly raw: (source: Node | undefined) => Converted };

export function statementsOf(source: Node | undefined, context: RawConverter): ShapeNode[] {
  return statementsOfUntyped(source, { get: context.raw });
}

export function listOf(sources: readonly Node[], context: RawConverter): ShapeNode[] {
  return listOfUntyped(sources, { get: context.raw });
}
