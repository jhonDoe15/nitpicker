export type ShapeFields = {
  readonly kind: string;
  readonly value?: string | undefined;
  readonly binding?: string;
  readonly literal?: string;
  readonly text?: string;
  readonly unstable?: true;
};

export type ShapeNode = ShapeFields & {
  readonly children: readonly ShapeNode[];
  readonly start?: number;
  readonly end?: number;
};

export type PlacedNode = ShapeNode & { readonly start: number; readonly end: number };

export type Converted = ShapeNode | readonly ShapeNode[];
