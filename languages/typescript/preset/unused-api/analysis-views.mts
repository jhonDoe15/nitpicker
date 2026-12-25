import type { ProgramLayout } from './workspace/workspace-types.mts';

export type AnalysisLayout = ProgramLayout & {
  readonly javascript: boolean;
  readonly isSourceFile: (relativePath: string) => boolean;
  projectCodeFiles(projectRoot: string): readonly string[];
};
