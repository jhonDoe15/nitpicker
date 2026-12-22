import type { Node } from 'web-tree-sitter';
import { depthFirst as untypedDepthFirst, chainOf as untypedChainOf } from '../../traversal.mts';
import {
  statementsOf as untypedStatementsOf,
  listOf as untypedListOf,
  uniqueNames as untypedUniqueNames,
  withSnippet as untypedWithSnippet,
} from '../unit-parts.mts';
import type { Converted, PlacedNode, ShapeNode } from './shape-types.mts';

type RawConverter = { readonly raw: (source: Node | undefined) => Converted };

export const depthFirst: <Item>(
  root: Item,
  children: (item: Item) => readonly Item[],
) => Iterable<Item> = untypedDepthFirst;

export const chainOf: <Item>(
  start: Item | undefined,
  next: (item: Item) => Item | undefined,
) => Item[] = untypedChainOf;

export const uniqueNames: <Item extends { readonly name: string }>(
  units: readonly Item[],
) => Item[] = untypedUniqueNames;

export const withSnippet: (node: Converted, text: string) => Converted = untypedWithSnippet;
export const placedWithSnippet: (node: PlacedNode, text: string) => PlacedNode = untypedWithSnippet;

const statementsOfUntyped: (
  source: Node | undefined,
  context: { readonly get: (source: Node | undefined) => Converted },
) => ShapeNode[] = untypedStatementsOf;

const listOfUntyped: (
  sources: readonly Node[],
  context: { readonly get: (source: Node | undefined) => Converted },
) => ShapeNode[] = untypedListOf;

export function statementsOf(source: Node | undefined, context: RawConverter): ShapeNode[] {
  return statementsOfUntyped(source, { get: context.raw });
}

export function listOf(sources: readonly Node[], context: RawConverter): ShapeNode[] {
  return listOfUntyped(sources, { get: context.raw });
}
