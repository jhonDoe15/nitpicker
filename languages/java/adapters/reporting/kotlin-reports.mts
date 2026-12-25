import { detektFindings, formatterFindings } from './kotlin-format-reports.mts';
import { readKotlinNotes } from './kotlin-notes/kotlin-notes.mts';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { createGeneratedFilter } from '../../ingest/kotlin-mutants/generated-filter.mts';
import { KOTLIN_REPORTS } from '../kotlin/report-names/kotlin-report-names.mts';
import { readKotlinClassLimitFindings } from '../kotlin/kotlin-class-limits.mts';
import { withDetektCountRatchets } from '../kotlin/detekt/detekt-counts.mts';
import { functionUnitLocator } from './function-locator.mts';
import { kotlinFormatAdvice } from '../kotlin/style/kotlin-format-advice.mts';
import {
  type Metrics,
  readKotlinCrapFindings,
  readKotlinMetrics,
  readKotlinStructureFindings,
} from '../kotlin/kotlin-metrics.mts';
import { readCompilerFindings } from '../kotlin/rules/kotlin-compiler.mts';
import { applyKotlinRuleMessages } from '../kotlin/rules/kotlin-messages.mts';
import {
  readCatchLogFindings,
  readTestAssertionFindings,
} from '../kotlin/rules/kotlin-source-rules.mts';
import { readSuppressionFindings } from '../kotlin/rules/kotlin-suppressions.mts';
import { withFrameworkAllowances } from '../kotlin/scan/framework-allowances.mts';
import { withoutCoveredCasts } from '../kotlin/scan/casts/cast-precedence.mts';
import { readKotlinSourceFindings } from '../kotlin/scan/kotlin-scan.mts';
import {
  readKotlinFanOutFindings,
  readKotlinReviewFindings,
} from '../kotlin/review-rules/review-findings.mts';
import { withoutCoveredFindings } from '../kotlin/review-rules/finding/review-finding.mts';
import { crashContained } from '../kotlin/review-rules/finding/rule-crash.mts';
import { withoutTransactionAwareCacheWrites } from '../spring/transactions/transaction-aware.mts';
import { springRoots } from '../spring/transactions/transaction-filters.mts';
import { withoutTransactionalCallers } from '../spring/transactions/transactional-callers.mts';
import { withoutSpringCoveredReads } from '../spring/configuration/covered-reads.mts';
import type { ReviewContext } from '../kotlin/review-rules/typed/review-context-types.mts';
import type { ModuleContext } from './typed/module-context.mts';
import type { JavaFinding } from '../typed/java-values.mts';
import type { JavaManifest } from '../../builds/typed/java-manifest.mts';
import { messageOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';

type GeneratedFilter = ReturnType<typeof createGeneratedFilter>;
const DEFAULT_ADVICE = kotlinFormatAdvice({
  ktfmtStyle: 'meta',
  ktfmtEditorconfig: false,
  editorconfigIgnored: false,
});
export function requireKotlinManifest(manifest: JavaManifest): void {
  if (manifest['kotlin'] !== true) {
    throw new Error(
      'The kotlin preset needs a project that applies the Kotlin plugin (org.jetbrains.kotlin.jvm, org.jetbrains.kotlin.multiplatform or org.jetbrains.kotlin.android for Gradle, kotlin-maven-plugin for Maven); this one does not',
    );
  }
}
export function jacocoSourceRoots({
  sourceRoots,
  manifest,
  kotlin,
}: Pick<ModuleContext, 'sourceRoots' | 'manifest' | 'kotlin'>): readonly string[] {
  return kotlin
    ? [...new Set([...sourceRoots, ...textsOf(manifest.kotlinSourceRoots)])]
    : sourceRoots;
}
export function kotlinGeneratedFilter({ reportRoot }: { reportRoot: string }): GeneratedFilter {
  const name = KOTLIN_REPORTS.mutationFacts;
  const report = path.join(reportRoot, name);
  if (!existsSync(report)) {
    throw new Error(
      [
        `The Kotlin mutation filter needs ${name} in ${reportRoot}.`,
        'The kotlin-psi program writes it beside the facts report;',
        'a build tool that skips the program (no Kotlin files) must write {"files":[]} there.',
      ].join(' '),
    );
  }
  try {
    return createGeneratedFilter(parseJson(readFileSync(report, 'utf8')));
  } catch (error) {
    throw new Error(
      `${name} in ${reportRoot} is unusable (${messageOf(error)}); run the kotlin-psi program again`,
      { cause: error },
    );
  }
}
function reviewViews(context: ModuleContext): ReviewContext {
  const { reportRoot, projectRoot, manifest, modules, foreignKeys } = context;
  return {
    reportRoot,
    projectRoot,
    manifest,
    modules,
    foreignKeys,
    buildViews: context.kotlinBuild,
    assertionHelpers: textsOf(context.conventions?.['kotlin.assertionHelpers']),
  };
}
type RuleInputs = {
  readonly metrics: Metrics;
  readonly views: ReviewContext;
  readonly advice: unknown;
};
function kotlinRuleFindings(
  context: ModuleContext,
  { metrics, views, advice }: RuleInputs,
): JavaFinding[] {
  const { reportRoot, projectRoot, manifest } = context;
  const { kotlinTestSourceRoots: testRoots = [], kotlinSourceRoots: sourceRoots = [] } = manifest;
  return withDetektCountRatchets(
    applyKotlinRuleMessages(
      withoutCoveredCasts([
        ...withFrameworkAllowances(detektFindings(reportRoot, advice), {
          projectRoot,
          testRoots,
          spring: manifest['spring'] === true,
        }),
        ...crashContained('source', () =>
          readKotlinSourceFindings(
            projectRoot,
            manifest,
            textsOf(context.conventions?.['kotlin.detachedWorkRunners']),
          ),
        ),
        ...crashContained('fan-out', () => readKotlinFanOutFindings(views).findings),
        ...readCompilerFindings(reportRoot, sourceRoots, testRoots),
      ]),
    ),
    metrics.detektCounts,
    functionUnitLocator({ ...context, kotlin: true }),
  );
}
export function readKotlinFindings(
  context: ModuleContext,
  crapLimit: number | undefined,
): JavaFinding[] {
  const { reportRoot, projectRoot, manifest, jacoco, classLimits } = context;
  const { kotlinTestSourceRoots: testRoots = [], kotlinSourceRoots: sourceRoots = [] } = manifest;
  const advice = context.formatAdvice ?? DEFAULT_ADVICE;
  const metrics = readKotlinMetrics(reportRoot);
  const views = reviewViews(context);
  const findings = withoutCoveredFindings(
    withoutSpringCoveredReads([
      ...kotlinRuleFindings(context, { metrics, views, advice }),
      ...readKotlinNotes(reportRoot),
      ...crashContained('suppression', () =>
        readSuppressionFindings(projectRoot, { sourceRoots, testRoots }),
      ),
      ...crashContained('catch logging', () =>
        readCatchLogFindings(projectRoot, { sourceRoots, testRoots }),
      ),
      ...crashContained('test assertion', () =>
        readTestAssertionFindings(projectRoot, testRoots, views.assertionHelpers),
      ),
      ...formatterFindings(reportRoot, manifest['kotlinFormatter'], advice),
      ...readKotlinReviewFindings(views),
      ...crashContained('structure', () => readKotlinStructureFindings(metrics, projectRoot)),
      ...crashContained('class limit', () => readKotlinClassLimitFindings(metrics, classLimits)),
      ...(jacoco === undefined
        ? []
        : crashContained('CRAP score', () =>
            readKotlinCrapFindings(metrics, { projectRoot, jacoco, crapLimit }),
          )),
    ]),
    classLimits,
  );
  const options = { projectRoot, roots: springRoots(context) };
  return withoutTransactionalCallers(
    withoutTransactionAwareCacheWrites(findings, options),
    options,
  );
}
