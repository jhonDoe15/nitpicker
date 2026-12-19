import type { Finding } from '../../static-checks/shared.mts';
import type { Layout } from '../../typed/head-policy.mts';
import { exceptionMatcher as untypedExceptionMatcher } from '../../../../../shared/rules/exceptions.mts';
import {
  layoutKnipProductionConfig as untypedLayoutKnipProductionConfig,
  withEntryExports as untypedWithEntryExports,
} from '../../../preset/unused-api/test-only/production-config.mts';
import {
  needsProductionRun as untypedNeedsProductionRun,
  testOnlyExportFindings as untypedTestOnlyExportFindings,
} from '../../../preset/unused-api/test-only/test-only-exports.mts';
import {
  type ReexportScan,
  reexportScan as untypedReexportScan,
} from '../../../preset/unused-api/test-only/reexported-exports.mts';
import type { PackagesInfo } from '../../../preset/unused-api/workspace/workspace-types.mts';
import type {
  KnipConfig,
  KnipReport,
} from '../../../preset/unused-api/test-only/typed/knip-types.mts';
import { loadPackages as untypedLoadPackages } from '../../../preset/unused-api/workspace/packages.mts';
import { testConsoleFindings as untypedTestConsoleFindings } from '../../../../../shared/rules/console/console-findings.mts';

export const testConsoleFindings: (
  report: { readonly entries: readonly unknown[] },
  context: {
    readonly analyzerName: string;
    readonly allow: unknown;
    readonly exceptions: readonly unknown[];
  },
) => Finding[] = untypedTestConsoleFindings;

export type { KnipConfig };

export type IsExcepted = (rule: string, ...candidates: readonly unknown[]) => boolean;

export const exceptionMatcher: (exceptions: readonly unknown[]) => IsExcepted =
  untypedExceptionMatcher;

export const layoutKnipProductionConfig: (config: KnipConfig, layout: Layout) => KnipConfig =
  untypedLayoutKnipProductionConfig;

export const withEntryExports: (config: KnipConfig) => KnipConfig = untypedWithEntryExports;

export const needsProductionRun: (packagesInfo: PackagesInfo, projectRoot: string) => boolean =
  untypedNeedsProductionRun;

export const loadPackages: (projectRoot: string, layout: Layout) => PackagesInfo =
  untypedLoadPackages;

export const testOnlyExportFindings: (run: {
  readonly normal: KnipReport;
  readonly production: KnipReport;
  readonly reexports:
    { readonly scan: ReexportScan; readonly entryExports: KnipReport } | undefined;
  readonly packagesInfo: PackagesInfo;
  readonly context: {
    readonly projectRoot: string;
    readonly analyzerName: string;
    readonly isExcepted: IsExcepted;
  };
}) => Finding[] = untypedTestOnlyExportFindings;

export type { ReexportScan };

export const reexportScan: (options: {
  readonly projectRoot: string;
  readonly entryPatterns: readonly string[];
  readonly packagesInfo: PackagesInfo;
  readonly layout: Layout;
}) => ReexportScan | undefined = untypedReexportScan;
