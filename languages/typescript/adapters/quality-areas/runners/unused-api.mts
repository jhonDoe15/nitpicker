import type { Finding } from '../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import type { KnipReport } from '../../../preset/unused-api/test-only/typed/knip-types.mts';
import { fieldOf, textsOf } from '../../../../../shared/values/readers.mts';
import { readHeadPolicy, readLayout } from '../../typed/head-policy.mts';
import { type KnipOutcome, knipReportOf as reportOf } from '../knip/knip-run.mts';
import {
  type KnipConfig,
  exceptionMatcher,
  layoutKnipProductionConfig,
  loadPackages,
  needsProductionRun,
  reexportScan,
  testOnlyExportFindings,
  withEntryExports,
} from '../typed/policy.mts';
import { failure } from './program/program-analysis.mts';

export type TestOnlyRuns = {
  readonly configs: readonly KnipConfig[];
  readonly findings: (normal: KnipReport, outcomes: readonly KnipOutcome[]) => Finding[];
};

const NO_RUNS: TestOnlyRuns = { configs: [], findings: () => [] };

function plannedRuns(options: QualityAreaOptions, config: KnipConfig): TestOnlyRuns {
  const layout = readLayout();
  const packagesInfo = loadPackages(options.projectRoot, layout);
  const hasTests = layout.projectCodeFiles(options.projectRoot).some(layout.isTestFile);
  if (!(hasTests && needsProductionRun(packagesInfo, options.projectRoot))) {
    return NO_RUNS;
  }
  const productionConfig = layoutKnipProductionConfig(config, layout);
  const { projectRoot, analyzerName } = options;
  const entryPatterns = textsOf(fieldOf(productionConfig, 'entry'));
  const scan = reexportScan({ projectRoot, entryPatterns, packagesInfo, layout });
  const context = {
    projectRoot,
    analyzerName,
    isExcepted: exceptionMatcher(readHeadPolicy().exceptions),
  };
  return {
    configs:
      scan === undefined
        ? [productionConfig]
        : [productionConfig, withEntryExports(productionConfig)],
    findings: (normal, [production, entryExports]) =>
      testOnlyExportFindings({
        normal,
        production: reportOf(production),
        reexports: scan === undefined ? undefined : { scan, entryExports: reportOf(entryExports) },
        packagesInfo,
        context,
      }),
  };
}

function failed(options: QualityAreaOptions, error: unknown): Finding[] {
  return failure(options, 'test-only-export', error);
}

export function testOnlyRuns(options: QualityAreaOptions, config: KnipConfig): TestOnlyRuns {
  try {
    const planned = plannedRuns(options, config);
    return {
      configs: planned.configs,
      findings: (normal, outcomes) => {
        try {
          return planned.findings(normal, outcomes);
        } catch (error) {
          return failed(options, error);
        }
      },
    };
  } catch (error) {
    return { configs: [], findings: () => failed(options, error) };
  }
}
