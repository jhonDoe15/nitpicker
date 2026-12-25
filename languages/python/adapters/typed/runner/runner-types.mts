import type { SpawnFunction } from '../../execution/typed/process-types.mts';
import type { ToolContextOptions } from '../context/tool-context-types.mts';
import type { ExceptionEntry } from '../../configuration/python-exceptions.mts';
import type { IngestedFinding, ReportPolicy } from '../report/report-types.mts';

export type RunnerSettings = {
  readonly exceptions?: readonly ExceptionEntry[];
  readonly [field: string]: unknown;
};

export type RunnerPolicy = ReportPolicy & {
  readonly exclude?: readonly string[];
  readonly duplicateSkippedFolders?: unknown;
  readonly quick?: unknown;
  readonly conventions?: Readonly<Record<string, unknown>> | undefined;
  readonly policyRoot?: string | undefined;
  readonly toolPrecedence?: ToolContextOptions['toolPrecedence'];
  readonly mutationScope?: unknown;
};

export type RunnerOptions = {
  readonly projectRoot: string;
  readonly liveRoot: string;
  readonly settings: RunnerSettings;
  readonly policy: RunnerPolicy;
  readonly spawn?: SpawnFunction | undefined;
};

export type RunnerReport = {
  readonly findings: readonly IngestedFinding[];
  readonly [section: string]: unknown;
};

export type ToolFailure = { readonly rule: string; readonly message: string };

export type ParsedArguments = RunnerOptions & { readonly part: string };
