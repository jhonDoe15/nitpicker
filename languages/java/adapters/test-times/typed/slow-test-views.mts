import type { InheritedMethod } from '../inherited-tests.mts';

export type TestCase = {
  readonly task: string;
  readonly file: string | undefined;
  readonly className: string;
  readonly name: string;
  readonly seconds: number;
  readonly containers?: readonly string[];
};
export type Method = { readonly line: number; readonly text: string };
export type SlowTest = {
  readonly testCase: TestCase;
  readonly source: string | undefined;
  readonly text: string | undefined;
  readonly method: Method | undefined;
  readonly declaring: InheritedMethod | undefined;
  readonly limit: number;
  readonly integration: boolean;
  readonly modulePath: string | undefined;
  readonly testRoots: readonly string[];
  readonly projectRoot: string;
};
export type SlowOptions = {
  readonly reportRoot: string;
  readonly projectRoot: string;
  readonly testRoots: readonly string[];
  readonly limits?: unknown;
  readonly baseline?: {
    readonly snapshot?: string | undefined;
    readonly baselineRoot?: string | undefined;
  };
  readonly modulePath?: string | undefined;
};
