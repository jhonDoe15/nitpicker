import path from 'node:path';
import { buildViews } from '../kotlin/review-rules/build-view.mts';
import { coveredByCpd, cpdParser } from '../../guards/cpd-duplicates.mts';
import { readProjectDuplicateFindings } from '../kotlin/kotlin-duplicates.mts';
import {
  isEmptyModule,
  readMainCheckstyle,
  readModuleJacoco,
  readReportModules,
  withModuleIdentity,
  withoutExcludedFiles,
} from '../gradle-reports/report-modules.mts';
import { errorProneFindings } from '../errorprone/java-errorprone.mts';
import { readCommentFindings } from '../comments/comment-findings.mts';
import { readInlineSuppressionFindings } from '../suppressions/java-suppressions.mts';
import { readGuardFindings } from '../../guards/index.mts';
import { dependencyUsageOf } from '../../guards/dependencies.mts';
import type { DependencyUsage } from '../../builds/classes/usage/engine-usage.mts';
import { withEffectsFindings } from '../effects/effects-findings.mts';
import { readJavaStructureFindings } from '../metrics/java-structure.mts';
import { testRunFindings } from '../test-runs/test-run-findings.mts';
import { readClassLimitFindings } from '../size/class-limits.mts';
import { modulesUnitLocator, sourceTextReader } from './function-locator.mts';
import { checkstyleFindings, formatFindings } from './format-findings.mts';
import { withoutRefutedFormat } from './skips/refuted-formatter.mts';
import { withoutMainMethodFindings } from './entry-point/main-method.mts';
import {
  docCommentsOnce,
  readDocCommentFindings,
  type DocCommentsRead,
} from '../doc-comments/doc-comment-findings.mts';
import { sarifFindings } from './sarif/sarif-reports.mts';
import { withoutSettledCharset } from './sarif/releases/default-charset.mts';
import { readCustomRuleFindings } from '../custom-rules/custom-rule-findings.mts';
import { projectWideReport, reportModuleProjects } from '../../builds/project-wide.mts';
import { applyRuleMessages } from '../../messages/rule-messages.mts';
import { readKotlinFindings, requireKotlinManifest } from './kotlin-reports.mts';
import { sourceLocator } from '../source-locator/source-locator.mts';
import { branchFindings, coverageFindings, ifTested } from './test-coverage/coverage-findings.mts';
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
import { findingsOf, type JavaFinding } from '../typed/java-values.mts';
import { lintedRoots, projectRoots } from './typed/module-roots.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import type { JavaManifest, ModuleReport } from '../../builds/typed/java-manifest.mts';
import type {
  ModuleContext,
  ReportingChoices,
  ReportPolicy,
  ReportRun,
} from './typed/module-context.mts';

type ModuleRun = ReportRun & {
  manifest: JavaManifest;
  modules: readonly ModuleReport[];
  options: ReportPolicy;
  nullFacts: () => NullFacts;
  startup: () => StartupFacts;
  dependencyUsage: DependencyUsage;
  docComments: DocCommentsRead;
};
type JavaReadout = { readonly findings: JavaFinding[]; readonly imports: unknown };

const KOTLIN = 'kotlin';

type ModuleFinish = () => JavaFinding[];

type LazyFacts = {
  readonly nullFacts: () => NullFacts;
  readonly startup: () => StartupFacts;
  readonly errorProne: (context: ModuleContext) => JavaFinding[];
};

function structureFindings(context: ModuleContext): JavaFinding[] {
  const { reportRoot, projectRoot, reactorRoot, classLimits } = context;
  return [
    ...readJavaStructureFindings(reportRoot, projectRoot, reactorRoot),
    ...readClassLimitFindings(reportRoot, { ...classLimits, projectRoot }),
  ];
}

function readModuleFindings(
  context: ModuleContext,
  crapLimit: number | undefined,
  { nullFacts, startup, errorProne }: LazyFacts,
): ModuleFinish {
  const { reportRoot, projectRoot, kotlin, manifest } = context;
  const testRoots = listsOf(manifest, 'testSourceRoots', 'kotlinTestSourceRoots');
  const skipped = skippedFiles(reportRoot);
  const structureSkipped = skipped.has(STRUCTURE_SKIPPED);
  const sources = { projectRoot, sourceRoots: listsOf(manifest, SOURCE_ROOTS) };
  function spotbugsFilter(log: unknown): unknown {
    const published = manifest['published'] === true;
    const seen = withoutOutsideAccess(log, { ...sources, published });
    return withoutSourceBackedSpotbugs(seen, sources, nullFacts);
  }
  const beforeErrorProne = [
    ...skippedToolFindings({
      reportRoot,
      javaStyle: context.javaStyle,
      moduleDir: context.module.moduleDir,
    }),
    ...sarifFindings({ ...context, spotbugsFilter }),
    ...readCustomRuleFindings(context),
  ];
  const afterErrorProne = [
    ...formatFindings(context),
    ...(skipped.has(CHECKSTYLE_SKIPPED) ? [] : checkstyleFindings(context)),
    ...coverageFindings(context, { crapLimit, structureSkipped }),
    ...(structureSkipped ? [] : structureFindings(context)),
    ...readDocCommentFindings({ projectRoot, manifest, kotlin, read: context.docComments }),
    ...ifTested(context.jacoco, (report) => branchFindings(context, report)),
    ...(kotlin ? readKotlinFindings(context, crapLimit) : []),
    ...readGuardFindings({
      ...context,
      locate: sourceLocator(projectRoot, lintedRoots(manifest)),
    }),
    ...testRunFindings(context, { reportRoot, projectRoot, testRoots }),
  ];
  return () => {
    const findings = [...beforeErrorProne, ...errorProne(context), ...afterErrorProne];
    const reported = withoutSettledCharset(findings, manifest['compiler']);
    const effects = withEffectsFindings(context, reported);
    return withoutStartupOnlyState(withoutBoundFields(effects, sources), startup);
  };
}

function reportingOf(
  options: ReportPolicy,
  module: ModuleReport,
  preset: string,
): ReportingChoices {
  const { modulePath, exceptions } = options;
  return {
    formatAdvice: options['formatAdvice'],
    conventions: options.conventions,
    javaStyle: textOf(options.javaStyle),
    classLimits: { thresholds: options.fileLimits, exceptions, modulePath },
    testTimes: { limits: options.testSeconds, baseline: options['baseline'], modulePath },
    featureLayout: { layout: options['featureLayout'], modulePath: modulePath ?? '' },
    testConsole: {
      allow: options.testConsoleAllow,
      exceptions,
      modulePath,
      moduleRoot: module.dir,
    },
    jacoco:
      options.quick === true || module.manifest['testsFailed'] === true
        ? undefined
        : readModuleJacoco(module, preset),
  };
}

function moduleContextFindings(
  projectRoot: string,
  module: ModuleReport,
  all: ModuleRun,
): ModuleFinish {
  const { manifest, modules, options, startup, ...run } = all;
  const preset = options.preset ?? 'java';
  const context: ModuleContext = {
    projectRoot,
    reactorRoot: options.reactorRoot ?? projectRoot,
    roots: projectRoots(projectRoot),
    reportRoot: module.reportRoot,
    manifest: module.manifest,
    module: { moduleDir: module.dir, modulePath: options.modulePath },
    sourceRoots: listsOf(module.manifest, SOURCE_ROOTS),
    lintedRoots: lintedRoots(module.manifest),
    allSourceRoots: textsOf(manifest.sourceRoots),
    modules,
    ...run,
    kotlin: preset === KOTLIN && module.manifest[KOTLIN] === true,
    quick: options.quick === true,
    buildIndex: options['buildIndex'],
    mutationOff: options.mutationOff === true,
    ...reportingOf(options, module, preset),
    mainCheckstyle: readMainCheckstyle(projectRoot, module, preset),
  };
  const finish = readModuleFindings(context, options.crapLimit, {
    nullFacts: all.nullFacts,
    startup,
    errorProne: (of) => errorProneFindings(joinedPart(options, 'errorProne'), of),
  });
  const readSource = sourceTextReader(projectRoot);
  return () => withModuleIdentity(withoutMainMethodFindings(finish(), readSource), module);
}

function reportRun(projectRoot: string, { cpdParser: given }: ReportPolicy): ReportRun {
  return {
    kotlinBuild: buildViews(),
    foreignKeys: foreignKeyGate(projectRoot),
    sequenceIds: sequenceGate(projectRoot),
    declarations: new Map(),
    sourceLists: new Map(),
    cpdParser: given ?? cpdParser(),
  };
}

function wideReport(projectRoot: string, run: ModuleRun, reportBase: string): JavaReadout {
  if (run.options.projectWide === false) {
    return { findings: [], imports: undefined };
  }
  const wide = projectWideReport(projectRoot, {
    projects: run.options.projects ?? reportModuleProjects(run.modules, 'root'),
    mergedRoot: path.join(reportBase, 'project'),
    manifest: run.manifest,
    kotlin: run.options.preset === KOTLIN,
    policy: run.options,
    classUses: run.options.classUses,
  });
  joinedPart(run.options, 'awaitDuplicates');
  const duplicates = readProjectDuplicateFindings(reportBase, {
    preset: run.options.preset ?? 'java',
    projectRoot,
    skip: coveredByCpd(run.modules, projectRoot, run.cpdParser),
  });
  return {
    findings: [...duplicates, ...wide.findings],
    imports: wide.imports,
  };
}

function moduleRunOf(
  projectRoot: string,
  { manifest, modules, options }: Pick<ModuleRun, 'manifest' | 'modules' | 'options'>,
): ModuleRun {
  const nullFacts = lazyNullFacts(
    { projectRoot, sourceRoots: textsOf(manifest.sourceRoots) },
    options.neverReturns ?? [],
  );
  const startup = moduleStartupFacts(projectRoot, options, [
    ...new Set(listsOf(manifest, SOURCE_ROOTS, 'kotlinSourceRoots')),
  ]);
  const dependencyUsage = dependencyUsageOf(modules.map((module) => module.reportRoot));
  const docComments = docCommentsOnce(projectRoot, { modules, kotlin: options.preset === KOTLIN });
  const run = { manifest, modules, options, nullFacts, startup, dependencyUsage, docComments };
  return { ...run, ...reportRun(projectRoot, options) };
}

function springFindingsOf(projectRoot: string, run: ModuleRun): ModuleFinish {
  const started = run.options['springFindings'];
  return isJoin(started) ? () => findingsOf(started()) : startSpringFindings(projectRoot, run);
}

export function readJavaFindings(projectRoot: string, options: ReportPolicy = {}): JavaReadout {
  const reportBase = textOf(options.reportBase);
  const preset = options.preset ?? 'java';
  const { manifest, modules } =
    options.report ?? readReportModules(reportBase, preset, projectRoot);
  if (preset === KOTLIN && options.requireKotlin !== false) {
    requireKotlinManifest(manifest);
  }
  const run = moduleRunOf(projectRoot, { manifest, modules, options });
  const spring = springFindingsOf(projectRoot, run);
  const moduleFinishes = modules
    .filter((module) => !isEmptyModule(projectRoot, module))
    .map((module) => moduleContextFindings(projectRoot, module, run));
  const wide = wideReport(projectRoot, run, reportBase);
  joinedPart(options, 'awaitEngineReports');
  const findings = applyRuleMessages(
    [
      ...withoutRefutedFormat(moduleFinishes, run),
      ...wide.findings,
      ...readInlineSuppressionFindings(projectRoot, lintedRoots(manifest)),
      ...readCommentFindings(projectRoot, lintedRoots(manifest)),
      ...spring(),
    ],
    { preset, javaStyle: options.javaStyle },
  );
  const locate = modulesUnitLocator(projectRoot, modules, preset === KOTLIN);
  return {
    findings: withJavaCountRatchets(withoutExcludedFiles(findings, modules), locate),
    imports: wide.imports,
  };
}
