import type { ExplainedCycle } from '../../../../shared/graph/explained-cycles.mts';

export type CycleEdge = { readonly source: string; readonly target: string };

export type FileEdge = CycleEdge & { readonly files: string };

export type CycleFeatures = {
  readonly explainedCycles: readonly ExplainedCycle[];
  readonly featureOf: (file: string) => string | undefined;
  readonly generatedFiles: ReadonlySet<string>;
};

export type CycleGraph = {
  readonly modules: readonly string[];
  readonly edges: readonly CycleEdge[];
  readonly packageOf: (name: string) => string;
  readonly fileOf: (name: string) => string;
  readonly hasFile?: ((name: string) => boolean) | undefined;
};
