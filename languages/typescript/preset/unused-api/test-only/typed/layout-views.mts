export type ProductionLayout = {
  readonly testRoots: readonly string[];
  readonly testGlobs: readonly string[];
  readonly sourceTestDirectoryGlobs: readonly string[];
  readonly runnableTestGlobs?: readonly string[];
};
