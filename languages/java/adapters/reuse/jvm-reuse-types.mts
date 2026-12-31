import type { SourceProject } from '../review-rules/review-types.mts';
import type { JavaFinding, JavaPolicy } from '../typed/java-values.mts';

export type ReuseUsage = {
  readonly modules: readonly { readonly file: string }[];
  readonly packages: readonly { readonly root: string; readonly published: boolean }[];
  readonly imports: readonly unknown[];
};

export type ReusePart = {
  readonly findings: readonly JavaFinding[];
  readonly entryFindings: readonly JavaFinding[];
  readonly usage: {
    readonly modules: readonly unknown[];
    readonly packages: readonly unknown[];
    readonly imports: readonly unknown[];
  };
};

export type ReuseProject = SourceProject & {
  readonly qualifier?: string | undefined;
  readonly reportRoot?: string | undefined;
};

export type ReuseOptions = {
  readonly projects: readonly ReuseProject[];
  readonly kotlin?: true | false;
  readonly policy?: JavaPolicy;
};
