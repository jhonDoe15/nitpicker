import { UNUSED_API_RULE_IDS } from '../../../shared/unused-api/unused-api-policy.mts';
import { goCouplingFindings } from './coupling/go-coupling.mts';
import { goDomainFindings } from './domain/go-domain.mts';
import { goFactFindings, readGoBaseline } from './facts/go-fact-findings.mts';
import { goFacts } from './facts/go-facts.mts';
import { goUnitFacts } from './near-duplicates/go-unit-facts.mts';
import { GO_LINT_TOOLS } from '../catalog/go-config.mts';
import { goStructureFindings } from './structure/go-structure.mts';
import { goSlowTestFindings } from './tests/go-slow-tests.mts';
import { goCoverageFindings } from './branch-coverage/go-coverage.mts';
import { raceCheckFindings, withoutRaceOnlyFailures } from './race/race-findings.mts';
import { goTestRuntimeFindings } from './test-runtime/go-test-runtime.mts';
import { goEntryPointFindings } from './entry-points/go-entry-points.mts';
import { readInspect } from './structure/go-inspect.mts';
import { readTestRun, testRunFindings } from './tests/go-test.mts';
import { readVetFindings } from './build/go-vet.mts';
import { formatFindings } from './formatting/go-format.mts';
import { lintFindings } from './lint/go-lint.mts';
import { readDeadcodeFindings } from './dead-code/go-deadcode.mts';
import { readFormatReport } from './go-steps.mts';
import { readGoDuplicateFindings } from './duplicates/go-duplicates.mts';
import { readTidyFindings } from './dead-code/go-mod-tidy.mts';
import { sharedRouteRule } from '../../../shared/exceptions/routes.mts';
import type { FindingRow, GoContext, GoFacts, GoPolicy, InspectReport } from './go-types.mts';

const UNUSED_LINT_RULE = 'U1000';

export function goRouteRule(finding: FindingRow): string | undefined {
  return GO_LINT_TOOLS.includes(finding.tool)
    ? `${finding.tool}/${finding.rule}`
    : sharedRouteRule(finding);
}

const GOFUMPT_LAYOUT_RULES = new Set(['empty-lines', 'comment-spacings']);

function formatterFindings(
  context: GoContext,
  report: Readonly<Record<string, readonly string[]>>,
) {
  return Object.entries(report).flatMap(([formatter, files]) =>
    formatFindings(context, { formatter, files }),
  );
}

function withoutGofumptOverlap(
  findings: readonly FindingRow[],
  report: Readonly<Record<string, readonly string[]>>,
) {
  const gofumptFiles = new Set(report['gofumpt'] ?? []);
  return findings.filter(
    (finding) =>
      finding.tool !== 'revive' ||
      !GOFUMPT_LAYOUT_RULES.has(finding.rule) ||
      !gofumptFiles.has(finding.path),
  );
}

function deadCodeFindings(
  context: GoContext,
  { facts, policy, lint }: { facts: GoFacts; policy: GoPolicy; lint: readonly FindingRow[] },
) {
  const factFindings = goFactFindings(facts, { policy, baseline: readGoBaseline(context) });
  const testOnly = factFindings.filter(({ rule }) => rule === UNUSED_API_RULE_IDS.testOnlyExport);
  const unused = lint.filter(({ rule }) => rule === UNUSED_LINT_RULE);
  return [
    ...factFindings,
    ...readDeadcodeFindings(context, { facts, testOnly, unused }),
    ...readTidyFindings(context),
  ];
}

function testReports(context: GoContext, report: InspectReport, policy: GoPolicy) {
  if (context.quick === true) {
    return { facts: {}, findings: [], coverage: [] };
  }
  const testRun = readTestRun(context.reportRoot);
  return {
    facts: { testRun },
    findings: [
      ...testRunFindings(withoutRaceOnlyFailures(testRun, context.reportRoot), context.snapshot),
      ...raceCheckFindings(context, testRun),
      ...goSlowTestFindings(context, testRun, report),
    ],
    coverage: goCoverageFindings(context, { report, testRun }, policy),
  };
}

export function readGoFindings(context: GoContext, policy: GoPolicy = {}): FindingRow[] {
  const report = readInspect(context.reportRoot);
  const tests = testReports(context, report, policy);
  const formatReport = readFormatReport(context.reportRoot);
  const lint = withoutGofumptOverlap(lintFindings(context), formatReport);
  const facts = goFacts(report, {
    module: context.module,
    ...tests.facts,
    units: goUnitFacts(context.projectRoot, report),
  });
  return [
    ...formatterFindings(context, formatReport),
    ...readVetFindings(context),
    ...lint,
    ...tests.findings,
    ...goStructureFindings(report, context.projectRoot, policy),
    ...tests.coverage,
    ...readGoDuplicateFindings(context.reportRoot, context.projectRoot),
    ...goCouplingFindings(report, context.module),
    ...goDomainFindings(report, context.module),
    ...goTestRuntimeFindings(context, { facts, report }),
    ...goEntryPointFindings(report, {
      facts,
      module: context.module,
      exceptions: policy.exceptions,
    }),
    ...deadCodeFindings(context, { facts, policy, lint }),
  ];
}
