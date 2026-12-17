import { realpathSync } from 'node:fs';
import path from 'node:path';
import { buildViews } from '../kotlin/review-rules/build-view.mts';
import { coveredByCpd } from '../../guards/cpd-duplicates.mts';
import { readProjectDuplicateFindings } from '../kotlin/kotlin-duplicates.mts';
import {
  isEmptyModule,
  readMainCheckstyle,
  readModuleJacoco,
  readReportModules,
  withModuleIdentity,
  withoutExcludedFiles,
} from '../gradle-reports/report-modules.mts';
import { readErrorProneFindings } from '../errorprone/java-errorprone.mts';
import { readCommentFindings } from '../comments/comment-findings.mts';
import { readInlineSuppressionFindings } from '../suppressions/java-suppressions.mts';
import { readSpringConfigFindings } from '../spring/java-spring.mts';
import { readGuardFindings } from '../../guards/index.mts';
import { withEffectsFindings } from '../effects/effects-findings.mts';
import { readJavaStructureFindings } from '../metrics/java-structure.mts';
import { testRunFindings } from '../test-runs/test-run-findings.mts';
import { readClassLimitFindings } from '../size/class-limits.mts';
import { modulesUnitLocator, sourceTextReader } from './function-locator.mts';
import { checkstyleFindings, formatFindings } from './format-findings.mts';
import { withoutMainMethodFindings } from './entry-point/main-method.mts';
import { readDocCommentFindings } from '../doc-comments/doc-comment-findings.mts';
import { sarifFindings } from './sarif/sarif-reports.mts';
import { readCustomRuleFindings } from '../custom-rules/custom-rule-findings.mts';
import { projectWideReport, reportModuleProjects } from '../../builds/project-wide.mts';
import { applyRuleMessages } from '../../messages/rule-messages.mts';
import { readKotlinFindings, requireKotlinManifest, sourceLocator } from './kotlin-reports.mts';
import {
  type Findings,
  type ModuleContext,
  branchFindings,
  coverageFindings,
  findingsFrom,
  ifTested,
} from './test-coverage/coverage-findings.mts';
import { withJavaCountRatchets } from './counts/java-counts.mts';
import {
  CHECKSTYLE_SKIPPED,
  STRUCTURE_SKIPPED,
  skippedFiles,
  skippedToolFindings,
} from './skips/skipped-tools.mts';
import { foreignKeyGate } from '../jpa/foreign-keys/key-gate.mts';
import { sequenceGate } from '../jpa/sequence-ids.mts';
import { withoutSourceBackedSpotbugs } from './null-findings/spotbugs-log.mts';
import { lazyNullFacts, type NullFacts } from './null-findings/never-returns.mts';
import { withoutBoundFields } from './null-findings/unwritten-fields.mts';
import { moduleStartupFacts, withoutStartupOnlyState } from './startup-state/startup-state.mts';
import type { StartupFacts } from './startup-state/startup-only.mts';
export { lazyStartupFacts } from './startup-state/startup-only.mts';
import { callUntyped } from '../typed/java-values.mts';
import { fieldOf, fieldsOf, listOf, textOf, textsOf } from '../../../../shared/values/readers.mts';

type Options = Readonly<Record<string, unknown>>;
type ReportRun = {
  readonly kotlinBuild: unknown;
  readonly foreignKeys: unknown;
  readonly sequenceIds: unknown;
};
type ModuleRun = ReportRun & {
  manifest: unknown;
  modules: readonly unknown[];
  options: Options;
  nullFacts: () => NullFacts;
  /** Which code runs only at startup, read once per run from the sources of every module. */
  startup: () => StartupFacts;
};
type JavaReadout = { readonly findings: unknown; readonly imports: unknown };

const SOURCE_ROOTS = 'sourceRoots';
const KOTLIN = 'kotlin';
const MANIFEST = 'manifest';

function listsOf(manifest: unknown, ...lists: readonly string[]): string[] {
  return lists.flatMap((list) => textsOf(fieldOf(manifest, list)));
}

function lintedRoots(manifest: unknown): string[] {
  return [...new Set(listsOf(manifest, SOURCE_ROOTS, 'testSourceRoots'))];
}

function projectRoots(projectRoot: string): string[] {
  const roots = [path.resolve(projectRoot), realpathSync(projectRoot)];
  return [...new Set([...roots, realpathSync.native(projectRoot)])];
}

function baselineRootOf(options: Options): string | undefined {
  const baseline = options['baseline'];
  const root = fieldOf(baseline, 'baselineRoot');
  return fieldOf(baseline, 'snapshot') === 'head' && root !== undefined
    ? path.join(textOf(root), textOf(options['modulePath'] ?? ''))
    : undefined;
}

function springFindings(projectRoot: string, manifest: unknown, options: Options): Findings {
  return fieldOf(manifest, 'spring') === true
    ? findingsFrom(readSpringConfigFindings, projectRoot, {
        ...fieldsOf(manifest),
        sourceRoots: [...new Set(listsOf(manifest, SOURCE_ROOTS, 'kotlinSourceRoots'))],
        baselineRoot: baselineRootOf(options),
      })
    : [];
}

function skippedSet(reportRoot: unknown): ReadonlySet<unknown> {
  const files: unknown = callUntyped(skippedFiles, reportRoot);
  return files instanceof Set ? files : new Set();
}

/**
 * A module's findings read in two steps: the tool reports now, and the merge of its effects
 * report in the returned finish, so the effects engine can still run while other modules and the
 * project-wide report are read.
 */
type ModuleFinish = () => Findings;

function readModuleFindings(
  context: ModuleContext,
  crapLimit: unknown,
  nullFacts: () => NullFacts,
  startup: () => StartupFacts,
): ModuleFinish {
  const { reportRoot, projectRoot, kotlin } = context;
  const testRoots = listsOf(context[MANIFEST], 'testSourceRoots', 'kotlinTestSourceRoots');
  const skipped = skippedSet(reportRoot);
  const structureSkipped = skipped.has(STRUCTURE_SKIPPED);
  const sources = { projectRoot, sourceRoots: listsOf(context[MANIFEST], SOURCE_ROOTS) };
  function spotbugsFilter(log: unknown): unknown {
    return withoutSourceBackedSpotbugs(log, sources, nullFacts);
  }
  const findings = [
    ...findingsFrom(skippedToolFindings, {
      reportRoot,
      javaStyle: context['javaStyle'],
      moduleDir: fieldOf(context['module'], 'moduleDir'),
    }),
    ...findingsFrom(sarifFindings, { ...context, spotbugsFilter }),
    ...findingsFrom(readCustomRuleFindings, { reportRoot, projectRoot, roots: context['roots'] }),
    ...findingsFrom(readErrorProneFindings, context),
    ...findingsFrom(formatFindings, context),
    ...(skipped.has(CHECKSTYLE_SKIPPED) ? [] : findingsFrom(checkstyleFindings, context)),
    ...coverageFindings(context, crapLimit, structureSkipped),
    ...(structureSkipped
      ? []
      : findingsFrom(readJavaStructureFindings, reportRoot, projectRoot, context['reactorRoot'])),
    ...findingsFrom(readDocCommentFindings, { projectRoot, manifest: context[MANIFEST], kotlin }),
    ...(structureSkipped
      ? []
      : findingsFrom(readClassLimitFindings, reportRoot, context['classLimits'])),
    ...ifTested(context['jacoco'], (report) => branchFindings(context, report)),
    ...(kotlin ? findingsFrom(readKotlinFindings, context, crapLimit) : []),
    ...findingsFrom(readGuardFindings, {
      ...context,
      locate: sourceLocator(projectRoot, lintedRoots(context[MANIFEST])),
    }),
    ...findingsFrom(testRunFindings, context, { reportRoot, projectRoot, testRoots }),
  ];
  return () => {
    const effects = listOf(callUntyped(withEffectsFindings, context, findings));
    return withoutStartupOnlyState(withoutBoundFields(effects, sources), startup);
  };
}

function reportingOf(options: Options, module: unknown, preset: string): Options {
  const { modulePath, exceptions } = options;
  return {
    formatAdvice: options['formatAdvice'],
    conventions: options['conventions'],
    javaStyle: options['javaStyle'],
    classLimits: { thresholds: options['fileLimits'], exceptions, modulePath },
    testTimes: { limits: options['testSeconds'], baseline: options['baseline'], modulePath },
    featureLayout: { layout: options['featureLayout'], modulePath },
    testConsole: {
      allow: options['testConsoleAllow'],
      exceptions,
      modulePath,
      moduleRoot: fieldOf(module, 'dir'),
    },
    jacoco:
      options['quick'] === true || fieldOf(fieldOf(module, MANIFEST), 'testsFailed') === true
        ? undefined
        : callUntyped(readModuleJacoco, module, preset),
  };
}

function moduleContextFindings(projectRoot: string, module: unknown, all: ModuleRun): ModuleFinish {
  const { manifest, modules, options, startup, ...run } = all;
  const preset = textOf(options['preset'] ?? 'java');
  const moduleManifest = fieldOf(module, MANIFEST);
  const context: ModuleContext = {
    projectRoot,
    reactorRoot: options['reactorRoot'] ?? projectRoot,
    roots: projectRoots(projectRoot),
    reportRoot: textOf(fieldOf(module, 'reportRoot')),
    manifest: moduleManifest,
    module: { moduleDir: fieldOf(module, 'dir'), modulePath: options['modulePath'] },
    sourceRoots: listsOf(moduleManifest, SOURCE_ROOTS),
    lintedRoots: lintedRoots(moduleManifest),
    allSourceRoots: fieldOf(manifest, SOURCE_ROOTS),
    modules,
    ...run,
    kotlin: preset === KOTLIN && fieldOf(moduleManifest, KOTLIN) === true,
    quick: options['quick'] === true,
    mutationOff: options['mutationOff'] === true,
    ...reportingOf(options, module, preset),
    mainCheckstyle: callUntyped(readMainCheckstyle, projectRoot, module, preset),
  };
  const finish = readModuleFindings(context, options['crapLimit'], all.nullFacts, startup);
  return () => {
    const kept = withoutMainMethodFindings(finish(), sourceTextReader(projectRoot));
    return listOf(withModuleIdentity(kept, module));
  };
}

/** Waits for the effects engine when the caller started it beside this read (`awaitEffects`). */
function awaitEffectsOf(options: Options): void {
  const awaitEffects = options['awaitEffects'];
  if (typeof awaitEffects === 'function') {
    callUntyped(awaitEffects);
  }
}

function reportRun(projectRoot: string): ReportRun {
  return {
    kotlinBuild: buildViews(),
    foreignKeys: foreignKeyGate(projectRoot),
    sequenceIds: sequenceGate(projectRoot),
  };
}

function wideReport(projectRoot: string, run: ModuleRun, reportBase: string): JavaReadout {
  if (run.options['projectWide'] === false) {
    return { findings: [], imports: undefined };
  }
  const wide = callUntyped(projectWideReport, projectRoot, {
    projects: callUntyped(reportModuleProjects, run.modules, 'root'),
    mergedRoot: path.join(reportBase, 'project'),
    manifest: run.manifest,
    kotlin: run.options['preset'] === KOTLIN,
    policy: run.options,
  });
  const duplicates = callUntyped(readProjectDuplicateFindings, reportBase, {
    preset: textOf(run.options['preset'] ?? 'java'),
    projectRoot,
    skip: coveredByCpd(run.modules, projectRoot),
  });
  return {
    findings: [...listOf(duplicates), ...listOf(fieldOf(wide, 'findings'))],
    imports: fieldOf(wide, 'imports'),
  };
}

export function readJavaFindings(projectRoot: string, options: Options = {}): JavaReadout {
  const reportBase = textOf(options['reportBase']);
  const preset = textOf(options['preset'] ?? 'java');
  const report: unknown = options['report'] ?? readReportModules(reportBase, preset, projectRoot);
  const manifest = fieldOf(report, MANIFEST);
  const modules = listOf(fieldOf(report, 'modules'));
  if (preset === KOTLIN && options['requireKotlin'] !== false) {
    requireKotlinManifest(manifest);
  }
  const nullFacts = lazyNullFacts(
    { projectRoot, sourceRoots: textsOf(fieldOf(manifest, SOURCE_ROOTS)) },
    textsOf(options['neverReturns']),
  );
  const startup = moduleStartupFacts(projectRoot, options, [
    ...new Set(listsOf(manifest, SOURCE_ROOTS, 'kotlinSourceRoots')),
  ]);
  const run = { manifest, modules, options, nullFacts, startup, ...reportRun(projectRoot) };
  const moduleFinishes = modules
    .filter((module) => !isEmptyModule(projectRoot, module))
    .map((module) => moduleContextFindings(projectRoot, module, run));
  const wide = wideReport(projectRoot, run, reportBase);
  awaitEffectsOf(options);
  const moduleFindings = moduleFinishes.flatMap((finish) => finish());
  const findings: unknown = callUntyped(
    applyRuleMessages,
    [
      ...moduleFindings,
      ...listOf(wide.findings),
      ...listOf(readInlineSuppressionFindings(projectRoot, lintedRoots(manifest))),
      ...listOf(readCommentFindings(projectRoot, lintedRoots(manifest))),
      ...springFindings(projectRoot, manifest, options),
    ],
    { preset, javaStyle: options['javaStyle'] },
  );
  const locate: unknown = modulesUnitLocator(projectRoot, modules, preset === KOTLIN);
  return {
    findings: callUntyped(
      withJavaCountRatchets,
      withoutExcludedFiles(listOf(findings), modules),
      locate,
    ),
    imports: wide.imports,
  };
}
