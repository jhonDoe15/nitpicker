import {
  classifyTestRuntime as untypedClassify,
  testRuntimeReport as untypedReport,
} from '../../../../../../shared/rules/test-runtime/classify.mts';
import { evaluateTestRuntime as untypedEvaluate } from '../../../../../../shared/rules/test-runtime/evaluate.mts';
import type { IngestedFinding } from '../../../../ingest/typed/ingest-types.mts';
import type { GraphEdge, RuntimeClassification, TestRuntimeReport } from './runtime-types.mts';

export const classifyTestRuntime: (
  test: string,
  options: {
    edges: ReadonlyMap<string, readonly GraphEdge[]>;
    isProduction: (node: string) => boolean;
    bridgesOf: (test: string, visited: Set<string>) => string[];
    bridgeCategory: string;
  },
) => RuntimeClassification = untypedClassify;

export const testRuntimeReport: (input: {
  tests: string[];
  excluded: string[];
  classify: (file: string) => RuntimeClassification;
}) => TestRuntimeReport = untypedReport;

export const evaluateTestRuntime: (
  report: TestRuntimeReport,
  analyzerName: string,
) => IngestedFinding[] = untypedEvaluate;
