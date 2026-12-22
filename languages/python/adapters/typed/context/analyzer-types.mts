import type {
  RunnerInvocation,
  RunnerLanguageAnalyzer,
} from '../../../../../core/tooling/runner-language/analyzers/runner-analyzer.mts';
import type { SpawnResult } from '../../execution/typed/process-types.mts';
import type { ToolContext, ToolSettings } from './tool-context-types.mts';

export type AnalyzerProbes = Map<string, SpawnResult>;

export type InvocationContext = {
  readonly projectRoot: string;
  readonly liveProjectRoot: string;
  readonly toolRoot: string;
  readonly baselineMovesFile: string | undefined;
  readonly mutationScope: unknown;
};

export type PythonInvocation = RunnerInvocation;

export type VersionReader = (context: ToolContext) => string;

export type PythonAnalyzer = RunnerLanguageAnalyzer<InvocationContext>;

export type AnalyzerSettings = ToolSettings;
