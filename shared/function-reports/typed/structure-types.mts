export type StructureEntry = {
  readonly name: string;
  readonly file: string;
  readonly start: number;
  readonly end: number;
  readonly signature?: string | undefined;
  readonly numberedAmongSameSource?: unknown;
  readonly [field: string]: unknown;
};

export type SourceCache = Map<string, string[]>;

export type SourceRange = { readonly file: string; readonly start: number; readonly end: number };

export type StructureOptions = {
  readonly hints?: Readonly<Record<string, string | undefined>> | undefined;
  readonly numberedAmongSameSource?: unknown;
  readonly textOf?: (sources: SourceCache, projectRoot: string, entry: StructureEntry) => string;
};
