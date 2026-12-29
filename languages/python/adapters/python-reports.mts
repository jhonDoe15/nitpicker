import { existsSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { containedPath } from '../../../core/fix/tool-steps/paths/contained-path.mts';
import { ingestCoverageBranches } from '../ingest/coverage-reports/coverage-branches.mts';
import { ingestCoverageJson } from '../ingest/coverage-reports/coverage-json.mts';
import { withoutLineNumbers } from '../ingest/identities.mts';
import { ingestRulesReport } from '../ingest/rules-report.mts';
import { applyRuleHints, RULES_TOOL } from '../rules/rule-hints.mts';
import { PYTHON_ANALYZER_NAME } from './python-analyzer.mts';
import { applyPythonExceptions } from './configuration/python-exceptions.mts';
import type { ExceptionEntry } from './configuration/python-exceptions.mts';
import {
  RULES_REPORT,
  readAllowances,
  readRegexSites,
  readTestFiles,
} from './analysis/python-ast-rules.mts';
import { FORMAT_REPORT, MANIFEST_REPORT, RUFF_REPORT } from './python-tools.mts';
import { COVERAGE_REPORT } from './execution/test-step.mts';
import { TYPES_REPORT } from './python-types.mts';
import { isGeneratedPython } from '../libraries/generated-files.mts';
import { readFactFindings, readFactImports } from './facts/python-facts.mts';
import { formatFindings, noTestsFinding, typeFindings } from './typed/report/report-ingest.mts';
import type {
  CrapInput,
  FindingsReport,
  IngestedFinding,
  PythonModule,
  ReadFindingsOptions,
  RuffExtras,
  RuffInput,
  RunInput,
  SarifResult,
  ShapeInput,
} from './typed/report/report-types.mts';
import type { KeepsOwner } from '../rules/filters/typed/allowed-form-types.mts';
import { readManifest, readTypesReport } from './typed/report/report-views.mts';
import type { UnitName } from '../../../shared/ingest/typed/report-types.mts';
import { withUtf16Columns } from '../../../shared/ingest/columns/utf16-columns.mts';
import { readTestRuntimeFindings } from './analysis/test-runtime/python-test-runtime.mts';
import { readSlowTestFindings } from './test-runs/slow-tests.mts';
import { readPythonCrapFindings } from './mutation/python-crap.mts';
import { readDependencyFindings } from './dependencies/dependency-findings.mts';
import { readConsoleFindings } from './test-results/console-output.mts';
import { withDeselectedTests } from './test-results/deselected-tests.mts';
import { pythonPersistence } from './persistence/python-persistence.mts';
import { pythonFeatureAnalysis } from './imports/python-feature-facts.mts';
import { ingestSarif, prepareSarif } from '../../../shared/ingest/sarif.mts';
import { listProductionModules } from './analysis/python-sources.mts';
import { designFindings } from './analysis/design/python-design.mts';
import { cycleFindings, outsideRootsFindings } from './imports/python-import-rules.mts';
import { withoutFrameworkForms } from './dependencies/python-frameworks.mts';
import { withoutAllowedForms } from '../rules/filters/ruff-allowed-forms.mts';
import { testFailureFindings } from './test-runs/test-failures.mts';
import { readStructureFunctions } from '../../../shared/function-reports/structure-report.mts';
import {
  pythonFileLimitFindings,
  readPythonFunctions,
  readPythonStructureFindings,
} from './analysis/python-structure.mts';
import { pytestStyle } from '../rules/libraries/pytest-style.mts';
import { readImportLinterFindings } from './analysis/python-import-linter.mts';
import { readDuplicateFindings } from './analysis/python-duplicates.mts';
import { readCouplingFindings, readImportsReport } from './analysis/python-coupling.mts';
import {
  pythonClassLimitFindings,
  pythonFolderDepthFindings,
  readClassesReport,
} from './size/python-size.mts';
import { moduleImportsSection } from '../../../shared/history/co-change/dependencies/module-imports.mts';
import { detectLibraries } from '../rules/libraries/project-libraries.mts';
import { withoutShadowedFindings } from '../rules/filters/shadowed-findings.mts';

const COLUMN_UNITS: Readonly<Record<string, UnitName>> = {
  ruff: 'code-points',
  mypy: 'ascii-only',
};

function readReport(reportRoot: string, name: string): string {
  return readFileSync(containedPath(reportRoot, name), 'utf8');
}

function readSource(projectRoot: string, file: string): string | undefined {
  const base = path.resolve(projectRoot);
  const absolute = path.resolve(base, file);
  if (!absolute.startsWith(base + path.sep)) {
    return undefined;
  }
  return existsSync(absolute) ? readFileSync(absolute, 'utf8') : undefined;
}

function readRuffFindings({
  reportRoot,
  roots,
  projectRoot,
  exceptions,
}: RuffInput): IngestedFinding[] {
  return ruffFindings(JSON.parse(readReport(reportRoot, RUFF_REPORT)), {
    roots,
    projectRoot,
    testFiles: readTestFiles(reportRoot),
    exceptions,
    ...readAllowances(reportRoot),
  });
}

function crapFindings({
  reportRoot,
  coverage,
  projectRoot,
  roots,
  crapLimit,
}: CrapInput): IngestedFinding[] {
  return readPythonCrapFindings({
    functions: readPythonFunctions(reportRoot),
    coverage,
    projectRoot,
    roots,
    crapLimit,
  });
}

export function readPythonFindings({
  projectRoot,
  reportRoot,
  crapLimit,
  policy = {},
  exceptions = [],
}: ReadFindingsOptions): FindingsReport {
  const manifest = readManifest(readReport(reportRoot, MANIFEST_REPORT));
  const roots = [...new Set([path.resolve(projectRoot), realpathSync(projectRoot)])];
  const imports = readImportsReport(reportRoot);
  const libraries = { ...detectLibraries(projectRoot), pytestStyle: pytestStyle(projectRoot) };
  const found = applyRuleHints(
    [
      ...readRuffFindings({ reportRoot, roots, projectRoot, exceptions }),
      ...formatFindings(readReport(reportRoot, FORMAT_REPORT), { roots, manifest }),
      ...typeFindings(readTypesReport(readReport(reportRoot, TYPES_REPORT)), roots),
      ...ingestRulesReport(
        withDeselectedTests(readReport(reportRoot, RULES_REPORT), { reportRoot, projectRoot }),
        libraries,
      ),
      ...ingestRulesReport(readRegexSites(reportRoot), libraries),
      ...readPythonStructureFindings(reportRoot, projectRoot),
      ...pythonFileLimitFindings(projectRoot, policy),
      ...testRunFindings({ manifest, reportRoot, projectRoot, roots, crapLimit }),
      ...readDuplicateFindings(reportRoot, projectRoot),
      ...readCouplingFindings(reportRoot, { layout: policy.layout }),
      ...readImportLinterFindings(reportRoot),
      ...readTestRuntimeFindings({ reportRoot, projectRoot, runner: manifest.testRunner }),
      ...(manifest.quick ? [] : testFailureFindings(manifest, policy.snapshot)),
      ...projectShapeFindings({ projectRoot, reportRoot, policy, imports, manifest }),
      ...readConsoleFindings(reportRoot, { projectRoot, manifest, headPolicy: policy.headPolicy }),
      ...readFactFindings(reportRoot, policy),
    ],
    libraries,
  );
  const findings = withUtf16Columns(
    withoutFrameworkForms(
      withoutShadowedFindings(found, { keepsOwner: ownerSurvives(exceptions) }),
      projectRoot,
      imports,
    ),
    {
      units: COLUMN_UNITS,
      readSource: (file: string) => readSource(projectRoot, file),
    },
  );
  return { findings, ...moduleImportsSection(readFactImports(reportRoot), policy.history) };
}

function testRunFindings({
  manifest,
  reportRoot,
  projectRoot,
  roots,
  crapLimit,
}: RunInput): IngestedFinding[] {
  if (manifest.quick) {
    return [];
  }
  const coverage = readReport(reportRoot, COVERAGE_REPORT);
  return [
    ...ingestCoverageJson(coverage, { roots }).findings,
    ...crapFindings({ reportRoot, coverage, projectRoot, roots, crapLimit }),
    ...(manifest.testsRan === false ? [noTestsFinding()] : []),
    ...ingestCoverageBranches(coverage, {
      roots,
      functions: readStructureFunctions(reportRoot),
      sourceText: (file: string) => readSource(projectRoot, file),
    }).findings,
  ];
}

function sizedModules<T extends { file: string }>(projectRoot: string, modules: readonly T[]): T[] {
  return modules.filter(({ file }) => !isGeneratedPython(projectRoot, file));
}

function baseModules(
  baselineRoot: string | undefined,
  sourceRoots: readonly string[],
): PythonModule[] | undefined {
  return baselineRoot === undefined
    ? undefined
    : sizedModules(baselineRoot, listProductionModules(baselineRoot, sourceRoots));
}

function projectShapeFindings({
  projectRoot,
  reportRoot,
  policy,
  imports,
  manifest,
}: ShapeInput): IngestedFinding[] {
  const limits = { thresholds: policy.fileLimits ?? {}, exceptions: policy.exceptions ?? [] };
  const classes = readClassesReport(reportRoot);
  const features = pythonFeatureAnalysis(imports, {
    policy,
    isGenerated: (file: string) => isGeneratedPython(projectRoot, file),
    persistence: pythonPersistence(imports, { classes, projectRoot }),
  });
  return [
    ...(manifest.quick
      ? []
      : readSlowTestFindings({
          reportRoot,
          projectRoot,
          limits: policy.testSeconds,
          baselineRoot: policy.baselineRoot,
          snapshot: policy.snapshot,
          testRunner: manifest.testRunner,
          testsRan: manifest.testsRan,
        })),
    ...pythonFolderDepthFindings(sizedModules(projectRoot, imports.modules), {
      ...limits,
      tests: sizedModules(projectRoot, imports.others ?? []).filter(({ kind }) => kind === 'test'),
      sourceRoots: manifest.sourceRoots ?? [],
      rootModules: baseModules(policy.baselineRoot, manifest.sourceRoots ?? []),
    }),
    ...pythonClassLimitFindings(classes, imports.modules, limits),
    ...features.findings,
    ...cycleFindings(imports, features),
    ...outsideRootsFindings(imports),
    ...readDependencyFindings({ reportRoot, projectRoot, snapshot: policy.snapshot }),
    ...designFindings({
      reportRoot,
      analyzerName: PYTHON_ANALYZER_NAME,
      headPolicy: policy.headPolicy,
    }),
  ];
}

function sourceLine(projectRoot: string, file: string, line: number): string | undefined {
  return readSource(projectRoot, file)?.split(/\r?\n/u)[line - 1];
}

const RUFF_CODE = /^[A-Z]+\d+$/u;

function ownerSurvives(exceptions: readonly ExceptionEntry[]): KeepsOwner {
  return ({ owner, path: file, line }) =>
    owner === undefined ||
    applyPythonExceptions(
      [
        {
          tool: RUFF_CODE.test(owner) ? 'ruff' : RULES_TOOL,
          rule: owner,
          path: file,
          identity: '',
          location: { line },
        },
      ],
      exceptions,
    ).length > 0;
}

export function ruffFindings(
  log: unknown,
  {
    roots,
    projectRoot,
    testFiles = [],
    supportFiles = [],
    allowed = [],
    exceptions = [],
  }: RuffExtras & { readonly roots: readonly string[]; readonly projectRoot: string },
): IngestedFinding[] {
  const prepared = prepareSarif(log, {
    roots,
    sourceRoots: [],
    projectRoot,
    identityKey: (result: SarifResult) => withoutLineNumbers(result.message?.text ?? ''),
  });
  return withoutAllowedForms(ingestSarif(prepared, { tool: 'ruff' }).findings, {
    testFiles,
    supportFiles,
    allowed,
    lineOf: (file: string, line: number) => sourceLine(projectRoot, file, line),
    keepsOwner: ownerSurvives(exceptions),
  });
}
