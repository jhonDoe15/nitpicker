import type { Node } from 'web-tree-sitter';
import type {
  Converted,
  PlacedNode,
  ShapeNode,
} from '../../../../../shared/near-duplicates/tree-sitter/shape-types.mts';

export type GoContext = {
  readonly raw: (source: Node | undefined) => Converted;
  readonly get: (source: Node | undefined) => ShapeNode;
  readonly name: (source: Node) => GoNameNode;
  readonly isFresh: (source: Node) => boolean;
  readonly isPackageType: (name: ShapeNode) => boolean;
  readonly isImport: (name: ShapeNode) => boolean;
};

export type GoConverter = (source: Node, context: GoContext) => Converted;

export type GoConverters = Readonly<Record<string, GoConverter>>;

export type GoNameNode = PlacedNode & { readonly addressTaken?: true };

export type PackageNames = {
  readonly all: ReadonlySet<string>;
  readonly types: ReadonlySet<string>;
};

export type FileNames = {
  readonly directory: string;
  readonly names: PackageNames;
  readonly imports: ReadonlyMap<string, string>;
};

export type UnitParts = {
  readonly name: string;
  readonly start: number;
  readonly end: number;
  readonly tokens: number;
  readonly final: boolean;
  readonly tree: PlacedNode;
};

export type GoUnit = UnitParts & { readonly id: string; readonly file: string };

export type GoSource = { readonly file: string; readonly text: string };
