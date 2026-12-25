import type TypeScript from 'typescript';
import type { AnalysisLayout } from '../../unused-api/analysis-views.mts';
import type { ReexportLayout } from '../../unused-api/test-only/reexported-exports.mts';

export type DesignLayout = AnalysisLayout &
  ReexportLayout & {
    readonly isGeneratedPath: (file: string) => boolean;
    readonly isTestPath: (file: string) => boolean;
    readonly isTestFile: (file: string) => boolean;
  };

export type FileInfo = {
  readonly insideProject: boolean;
  readonly role: string;
  readonly path: string;
};

export type DesignContext = {
  readonly checker: TypeScript.TypeChecker;
  readonly program: TypeScript.Program;
  readonly files: readonly TypeScript.SourceFile[];
  readonly fileInfo: ReadonlyMap<string, FileInfo>;
};

export type Frameworks = { readonly defaultExports?: readonly string[] };
