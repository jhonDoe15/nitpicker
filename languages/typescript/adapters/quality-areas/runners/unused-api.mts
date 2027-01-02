import type { Finding } from '../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import type {
  KnipReport,
  KnipConfig,
} from '../../../preset/unused-api/test-only/typed/knip-types.mts';
import { fieldOf, textsOf } from '../../../../../shared/values/readers.mts';
import { type KnipOutcome, knipReportOf as reportOf } from '../knip/knip-run.mts';
import { readHeadPolicy, readLayout } from '../../../preset/head-policy.mts';
import { exceptionMatcher } from '../../../../../shared/rules/exceptions.mts';
import {
  layoutKnipProductionConfig,
  withEntryExports,
} from '../../../preset/unused-api/test-only/production-config.mts';
import { loadPackages } from '../../../preset/unused-api/workspace/packages.mts';
import {
  needsProductionRun,
  testOnlyExportFindings,
} from '../../../preset/unused-api/test-only/test-only-exports.mts';
import { reexportScan } from '../../../preset/unused-api/test-only/reexported-exports.mts';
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
  const scan = reexportScan({
    projectRoot,
    entryPatterns,
    packagesInfo,
    layout,
    environment: options.environment,
  });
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
