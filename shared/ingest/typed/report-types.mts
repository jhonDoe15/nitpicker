export type FormatCheckOptions = {
  readonly tool?: string | undefined;
  readonly message?: string | undefined;
  readonly root?: string | undefined;
};

export type UnitName = 'ascii-only' | 'code-points' | 'tab-stops' | 'checkstyle-tab-stops';

export type UnitSpec = { readonly unit: UnitName; readonly tabWidth?: number | undefined };

export type ColumnLocation = {
  readonly line?: number | undefined;
  readonly column?: number | undefined;
  readonly [field: string]: unknown;
};

export type ColumnFinding = {
  readonly tool: string;
  readonly path: string;
  readonly location?: ColumnLocation | undefined;
};

export type ColumnSettings = {
  readonly units: Readonly<Record<string, UnitName | UnitSpec | undefined>>;
  readonly readSource: (file: string) => string | undefined;
};
