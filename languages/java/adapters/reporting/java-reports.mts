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
import type { DeclarationCache } from '../errorprone/fluent/fluent-returns.mts';
import type { SourceLists } from '../errorprone/lombok/source-text.mts';
import { readCommentFindings } from '../comments/comment-findings.mts';
import { readInlineSuppressionFindings } from '../suppressions/java-suppressions.mts';
import { readGuardFindings } from '../../guards/index.mts';
import { withEffectsFindings } from '../effects/effects-findings.mts';
import { readJavaStructureFindings } from '../metrics/java-structure.mts';
import { testRunFindings } from '../test-runs/test-run-findings.mts';
import { readClassLimitFindings } from '../size/class-limits.mts';
import { modulesUnitLocator, sourceTextReader } from './function-locator.mts';
import { checkstyleFindings, formatFindings } from './format-findings.mts';
import { withoutRefutedFormat } from './skips/refuted-formatter.mts';
import { withoutMainMethodFindings } from './entry-point/main-method.mts';
import { readDocCommentFindings } from '../doc-comments/doc-comment-findings.mts';
import { sarifFindings } from './sarif/sarif-reports.mts';
import { withoutSettledCharset } from './sarif/releases/default-charset.mts';
import { readCustomRuleFindings } from '../custom-rules/custom-rule-findings.mts';
import { projectWideReport, reportModuleProjects } from '../../builds/project-wide.mts';
import { applyRuleMessages } from '../../messages/rule-messages.mts';
import { readKotlinFindings, requireKotlinManifest } from './kotlin-reports.mts';
import { sourceLocator } from '../source-locator/source-locator.mts';
import {
  type Findings,
  type ModuleContext,
  branchFindings,
  coverageFindings,
  findingsFrom,
  ifTested,
} from './test-coverage/coverage-findings.mts';
import { isJoin, joinedPart } from '../collect/after-build/joined-part.mts';
import { withJavaCountRatchets } from './counts/java-counts.mts';
import {
  CHECKSTYLE_SKIPPED,
  STRUCTURE_SKIPPED,
  skippedFiles,
  skippedToolFindings,
} from './skips/skipped-tools.mts';
import { foreignKeyGate } from '../schema/key-gate.mts';
import { sequenceGate } from '../jpa/sequence-ids.mts';
import { withoutSourceBackedSpotbugs } from './null-findings/spotbugs-log.mts';
import { lazyNullFacts, type NullFacts } from './null-findings/never-returns.mts';
import { withoutBoundFields } from './null-findings/unwritten-fields.mts';
import { withoutOutsideAccess } from './field-findings/outside-access.mts';
import { moduleStartupFacts, withoutStartupOnlyState } from './startup-state/startup-state.mts';
import type { StartupFacts } from './startup-state/startup-only.mts';

export { lazyStartupFacts } from './startup-state/startup-only.mts';
import {
  listsOf,
  SOURCE_ROOTS,
  startSpringFindings,
} from './spring-config/spring-config-findings.mts';
import { callUntyped } from '../typed/java-values.mts';
import { fieldOf, listOf, textOf, textsOf, fieldsOf } from '../../../../shared/values/readers.mts';

type Options = Readonly<Record<string, unknown>>;
type ReportRun = {
  readonly kotlinBuild: unknown;
  readonly foreignKeys: unknown;
  readonly sequenceIds: unknown;
  readonly declarations: DeclarationCache;
  readonly sourceLists: SourceLists;
};
type ModuleRun = ReportRun & {
  manifest: unknown;
  modules: readonly unknown[];
  options: Options;
  nullFacts: () => NullFacts;
  startup: () => StartupFacts;
};
type JavaReadout = { readonly findings: unknown; readonly imports: unknown };

const KOTLIN = 'kotlin';
const MANIFEST = 'manifest';

function lintedRoots(manifest: unknown): string[] {
  return [...new Set(listsOf(manifest, SOURCE_ROOTS, 'testSourceRoots'))];
}

function projectRoots(projectRoot: string): string[] {
  const roots = [path.resolve(projectRoot), realpathSync(projectRoot)];
  return [...new Set([...roots, realpathSync.native(projectRoot)])];
}

type ModuleFinish = () => Findings;

type LazyFacts = { readonly nullFacts: () => NullFacts; readonly startup: () => StartupFacts };

function structureFindings({ reportRoot, projectRoot, ...context }: ModuleContext): Findings {
  const limits = { ...fieldsOf(context['classLimits']), projectRoot };
  return [
    ...findingsFrom(readJavaStructureFindings, reportRoot, projectRoot, context['reactorRoot']),
    ...findingsFrom(readClassLimitFindings, reportRoot, limits),
  ];
}

function readModuleFindings(
  context: ModuleContext,
  crapLimit: unknown,
  { nullFacts, startup }: LazyFacts,
): ModuleFinish {
  const { reportRoot, projectRoot, kotlin } = context;
  const testRoots = listsOf(context[MANIFEST], 'testSourceRoots', 'kotlinTestSourceRoots');
  const skipped = skippedFiles(reportRoot);
  const structureSkipped = skipped.has(STRUCTURE_SKIPPED);
  const sources = { projectRoot, sourceRoots: listsOf(context[MANIFEST], SOURCE_ROOTS) };
  function spotbugsFilter(log: unknown): unknown {
    const published = fieldOf(context[MANIFEST], 'published') === true;
    const seen = withoutOutsideAccess(log, { ...sources, published });
    return withoutSourceBackedSpotbugs(seen, sources, nullFacts);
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
    ...coverageFindings(context, { crapLimit, structureSkipped }),
    ...(structureSkipped ? [] : structureFindings(context)),
    ...findingsFrom(readDocCommentFindings, { projectRoot, manifest: context[MANIFEST], kotlin }),
    ...ifTested(context['jacoco'], (report) => branchFindings(context, report)),
    ...(kotlin ? findingsFrom(readKotlinFindings, context, crapLimit) : []),
    ...findingsFrom(readGuardFindings, {
      ...context,
      locate: sourceLocator(projectRoot, lintedRoots(context[MANIFEST])),
    }),
    ...findingsFrom(testRunFindings, context, { reportRoot, projectRoot, testRoots }),
  ];
  return () => {
    const reported = withoutSettledCharset(findings, fieldOf(context[MANIFEST], 'compiler'));
    const effects = listOf(callUntyped(withEffectsFindings, context, reported));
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
    buildIndex: options['buildIndex'],
    mutationOff: options['mutationOff'] === true,
    ...reportingOf(options, module, preset),
    mainCheckstyle: callUntyped(readMainCheckstyle, projectRoot, module, preset),
  };
  const finish = readModuleFindings(context, options['crapLimit'], {
    nullFacts: all.nullFacts,
    startup,
  });
  const readSource = sourceTextReader(projectRoot);
  return () => listOf(withModuleIdentity(withoutMainMethodFindings(finish(), readSource), module));
}

function reportRun(projectRoot: string): ReportRun {
  return {
    kotlinBuild: buildViews(),
    foreignKeys: foreignKeyGate(projectRoot),
    sequenceIds: sequenceGate(projectRoot),
    declarations: new Map(),
    sourceLists: new Map(),
  };
}

function wideReport(projectRoot: string, run: ModuleRun, reportBase: string): JavaReadout {
  if (run.options['projectWide'] === false) {
    return { findings: [], imports: undefined };
  }
  const wide: unknown = callUntyped(projectWideReport, projectRoot, {
    projects: callUntyped(reportModuleProjects, run.modules, 'root'),
    mergedRoot: path.join(reportBase, 'project'),
    manifest: run.manifest,
    kotlin: run.options['preset'] === KOTLIN,
    policy: run.options,
    classUses: run.options['classUses'],
  });
  joinedPart(run.options, 'awaitDuplicates');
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

function moduleRunOf(
  projectRoot: string,
  { manifest, modules, options }: Pick<ModuleRun, 'manifest' | 'modules' | 'options'>,
): ModuleRun {
  const nullFacts = lazyNullFacts(
    { projectRoot, sourceRoots: textsOf(fieldOf(manifest, SOURCE_ROOTS)) },
    textsOf(options['neverReturns']),
  );
  const startup = moduleStartupFacts(projectRoot, options, [
    ...new Set(listsOf(manifest, SOURCE_ROOTS, 'kotlinSourceRoots')),
  ]);
  return { manifest, modules, options, nullFacts, startup, ...reportRun(projectRoot) };
}

function springFindingsOf(projectRoot: string, run: ModuleRun): () => Findings {
  const started = run.options['springFindings'];
  return isJoin(started)
    ? () => listOf(callUntyped(started))
    : startSpringFindings(projectRoot, run);
}

export function readJavaFindings(projectRoot: string, options: Options = {}): JavaReadout {
  const reportBase = textOf(options['reportBase']);
  const preset = textOf(options['preset'] ?? 'java');
  const report = options['report'] ?? readReportModules(reportBase, preset, projectRoot);
  const manifest = fieldOf(report, MANIFEST);
  const modules = listOf(fieldOf(report, 'modules'));
  if (preset === KOTLIN && options['requireKotlin'] !== false) {
    requireKotlinManifest(manifest);
  }
  const run = moduleRunOf(projectRoot, { manifest, modules, options });
  const spring = springFindingsOf(projectRoot, run);
  const moduleFinishes = modules
    .filter((module) => !isEmptyModule(projectRoot, module))
    .map((module) => moduleContextFindings(projectRoot, module, run));
  const wide = wideReport(projectRoot, run, reportBase);
  joinedPart(options, 'awaitEngineReports');
  const findings: unknown = callUntyped(
    applyRuleMessages,
    [
      ...withoutRefutedFormat(moduleFinishes, run),
      ...listOf(wide.findings),
      ...listOf(readInlineSuppressionFindings(projectRoot, lintedRoots(manifest))),
      ...listOf(readCommentFindings(projectRoot, lintedRoots(manifest))),
      ...spring(),
    ],
    { preset, javaStyle: options['javaStyle'] },
  );
  const locate = modulesUnitLocator(projectRoot, modules, preset === KOTLIN);
  return {
    findings: callUntyped(
      withJavaCountRatchets,
      withoutExcludedFiles(listOf(findings), modules),
      locate,
    ),
    imports: wide.imports,
  };
}
