type GateResult = {
  readonly exitCode: unknown;
  readonly text: string;
  readonly json: (name: string) => unknown;
  readonly enforceable: () => string[];
};

export type TypescriptProject = {
  readonly commitBranch: (
    name: string,
    files: Readonly<Record<string, string>>,
    from: string,
  ) => void;
  readonly gate: (
    branch: string,
    options: {
      readonly base?: string;
      readonly analyzers: string[];
      readonly extraArguments?: string[];
    },
  ) => GateResult;
  readonly remove: () => void;
};
