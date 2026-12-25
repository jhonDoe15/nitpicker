import type { ImportsReport, PythonModule } from '../../analysis/typed/python-graph-types.mts';
import type { IngestedFinding } from '../../../ingest/typed/ingest-types.mts';
import type { FormOptions } from '../../../rules/filters/typed/allowed-form-types.mts';
import type { ExceptionEntry } from '../../configuration/python-exceptions.mts';

export type Manifest = {
  readonly quick?: unknown;
  readonly testsRan?: unknown;
  readonly testRunner?: string;
  readonly formatter: string;
  readonly formatterDetected?: unknown;
  readonly sourceRoots?: readonly string[];
  readonly [field: string]: unknown;
};

export type ReportPolicy = {
  readonly layout?: unknown;
  readonly snapshot?: string;
  readonly history?: unknown;
  readonly headPolicy?: Readonly<Record<string, unknown>> | undefined;
  readonly baselineRoot?: string | undefined;
  readonly fileLimits?: Readonly<Record<string, unknown>> | undefined;
  readonly exceptions?: readonly ExceptionEntry[];
  readonly crapLimit?: number | undefined;
  readonly testSeconds?: unknown;
  readonly baselineMovesFile?: string | undefined;
  readonly [field: string]: unknown;
};

export type ReadFindingsOptions = {
  readonly projectRoot: string;
  readonly reportRoot: string;
  readonly crapLimit?: number | undefined;
  readonly policy?: ReportPolicy;
  readonly exceptions?: readonly ExceptionEntry[] | undefined;
};

export type RuffExtras = {
  readonly testFiles?: readonly string[];
  readonly supportFiles?: readonly string[];
  readonly allowed?: FormOptions['allowed'];
  readonly exceptions?: readonly ExceptionEntry[];
};

export type { IngestedFinding };

export type { PythonModule };

export type FindingsReport = {
  findings: IngestedFinding[];
  readonly [section: string]: unknown;
};

export type RuffInput = {
  readonly reportRoot: string;
  readonly roots: readonly string[];
  readonly projectRoot: string;
  readonly exceptions: readonly ExceptionEntry[];
};

export type CrapInput = {
  readonly reportRoot: string;
  readonly coverage: string;
  readonly projectRoot: string;
  readonly roots: readonly string[];
  readonly crapLimit?: number | undefined;
};

export type RunInput = Omit<CrapInput, 'coverage'> & { readonly manifest: Manifest };

export type ShapeInput = {
  readonly projectRoot: string;
  readonly reportRoot: string;
  readonly policy: ReportPolicy;
  readonly imports: ImportsReport;
  readonly manifest: Manifest;
};

export type SarifResult = { readonly message?: { readonly text?: string } };

export type TypesReport = { readonly checker: string; readonly output: string };
