import type {
  Edge,
  GraphDependency,
  RuntimeReport,
  TestClassification,
} from './analysis-types.mts';
import {
  classifyTestRuntime as untypedClassifyTestRuntime,
  testRuntimeReport as untypedTestRuntimeReport,
} from '../../../../shared/rules/test-runtime/classify.mts';
import { isTypeOnlyDependency as untypedIsTypeOnlyDependency } from '../dependency-graph/cruise.mts';

export function isTypeOnlyDependency(dependency: GraphDependency): boolean {
  return untypedIsTypeOnlyDependency({
    ...dependency,
    preCompilationOnly: dependency.preCompilationOnly === true,
  });
}
export const classifier: {
  classify(
    test: string,
    options: {
      edges: Map<string, Edge[]>;
      isProduction: (source: string) => boolean;
      bridgesOf?: ((test: string, visited: Set<string>) => string[]) | undefined;
    },
  ): TestClassification;
} = { classify: untypedClassifyTestRuntime };
export const reporter: {
  report(input: {
    tests: string[];
    excluded?: string[] | undefined;
    classify: (source: string) => TestClassification;
  }): RuntimeReport;
} = { report: untypedTestRuntimeReport };
