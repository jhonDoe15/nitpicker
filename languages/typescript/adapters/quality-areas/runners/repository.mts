import type { Finding } from '../../static-checks/shared.mts';
import type { AreaReport, QualityAreaOptions } from '../typed/area-types.mts';
import { parseReportJson, policyExport, runDependencyCruiser } from '../typed/tooling.mts';
import {
  normalizeBaselineExpansions,
  normalizeCoupling,
  normalizeTestRuntime,
  normalizeStructure,
} from '../reporting/repository.mts';
import { normalizeDeadCode, withDeadCodeSourceHashes } from '../reporting/dead-code.mts';
import path from 'node:path';
import { existsSync, readFileSync } from 'node:fs';
import { containedPath } from '../../../../../core/fix/tool-steps/paths/contained-path.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import type { Layout } from '../../typed/head-policy.mts';
import type { KnipConfig } from '../../../preset/unused-api/test-only/typed/knip-types.mts';
import { withFunctionSourceHashes } from '../reporting/source-hashes.mts';
import { layoutKnipConfig, graphImports } from '../typed/repository.mts';
import { spawnedEntryFiles } from '../../dependency-graph/spawned-entries.mts';
import { runTypedStructure } from './program/typed-structure.mts';
import { withPackageEntries } from '../knip/package-entries.mts';
import { existingRoots } from '../../../preset/layout.mts';
import { readHeadPolicy, readLayout } from '../../../preset/head-policy.mts';
import { baselinePathsOf } from '../../../../../shared/rules/facts/baseline.mts';
import { hash } from '../../../../../shared/rules/finding-parts.mts';
import {
  moduleImportsSection,
  wantsModuleImports,
} from '../../../../../shared/history/co-change/dependencies/module-imports.mts';
import { typescriptStructureProjectFindings } from '../../../preset/structure/project-findings.mts';
import { knipConfigOf } from '../../../preset/typed/tool-config/tool-config-guards.mts';
import { loadedFolders } from '../knip/entries/loaded/loaded-folders.mts';
import { withProjectKnipConfig } from '../knip/knip-run.mts';
import { runsWithLoadedFiles, unusedFilesOf } from './loaded/loaded-files-runs.mts';
import { calledFromGradle } from '../knip/report/gradle-called.mts';
import { loadedByName } from '../knip/report/loaded-by-name.mts';
import { rootListedConfigDependency } from '../knip/report/root-listed.mts';
import { wholeFileHash } from '../hashing/whole-file-hash.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';

const CODING_STANDARDS = 'languages/typescript/preset/coding-standards/check.mjs';
const TEST_RUNTIME = 'languages/typescript/preset/test-runtime/analyze.mjs';

type AnalyzeRoot = (root: string) => Finding[] | Promise<Finding[]>;

export async function runCodingStandards(options: QualityAreaOptions): Promise<Finding[]> {
  const collectSignals = await policyExport(options, CODING_STANDARDS, 'collectSignals');
  const collectArchitectureSignals = await policyExport(
    options,
    CODING_STANDARDS,
    'collectArchitectureSignals',
  );
  const compareSignals = await policyExport(options, CODING_STANDARDS, 'compareSignals');
  const baselineRelativePath = options.legacyInventory;
  const baseline = readOptionalBaseline(options.projectPolicyRoot, baselineRelativePath);
  const collected = [
    ...listOf(await collectSignals(options.projectRoot, options.policyRoot)),
    ...listOf(collectArchitectureSignals(options.projectRoot)),
  ];
  const signals = collected.filter((signal) => !isUnparsed(signal));
  const findings = listOf(compareSignals(signals, baseline)).map((signal) => ({
    tool: options.analyzerName,
    rule: textOf(fieldOf(signal, 'rule')),
    path: textOf(fieldOf(signal, 'file')),
    identity: `source:${hash(fieldOf(signal, 'source'))}|count:${textOf(fieldOf(signal, 'count'))}`,
    message: signalMessage(signal),
    classification: 'enforceable',
  }));
  if (options.snapshot === 'head' && options.baselineRoot !== undefined) {
    const baseBaseline = readOptionalBaseline(options.baselineRoot, baselineRelativePath);
    appendAll(findings, normalizeBaselineExpansions(baseBaseline, baseline, options.analyzerName));
  }
  return [...findings, ...unparsedNotes(collected, options.analyzerName)];
}

function unparsedSourceNotes(analysis: unknown, analyzerName: string): Finding[] {
  return listOf(fieldOf(analysis, 'unparsed')).map((entry) => {
    const file = textOf(fieldOf(entry, 'file'));
    return {
      tool: analyzerName,
      rule: 'unparsed-file',
      path: file,
      identity: 'unparsed-file',
      message: `structure could not parse ${file} (${textOf(fieldOf(entry, 'reason'))}), so it measured the other files only.`,
      classification: 'descriptive',
    };
  });
}

function isUnparsed(signal: unknown): boolean {
  return fieldOf(signal, 'unparsed') === true;
}

function unparsedNotes(signals: readonly unknown[], analyzerName: string): Finding[] {
  return signals.filter(isUnparsed).map((signal) => ({
    tool: analyzerName,
    rule: textOf(fieldOf(signal, 'rule')),
    path: textOf(fieldOf(signal, 'file')),
    identity: textOf(fieldOf(signal, 'rule')),
    message: signalMessage(signal),
    classification: 'descriptive',
  }));
}

function signalMessage(signal: unknown): string {
  const message = fieldOf(signal, 'message');
  return message === undefined || message === null
    ? `New coding-standard site: ${textOf(fieldOf(signal, 'source'))}`
    : textOf(message);
}

function readOptionalBaseline(root: string, relativePath: string): unknown[] {
  const baselinePath = containedPath(root, relativePath);
  if (!existsSync(baselinePath)) {
    return [];
  }
  return [...listOf(fieldOf(parseReportJson(readFileSync(baselinePath, 'utf8')), 'sites'))];
}

async function perSourceRoot(
  options: QualityAreaOptions,
  layout: Layout,
  analyze: AnalyzeRoot,
): Promise<Finding[]> {
  const roots = existingRoots(options.projectRoot, layout.sourceRoots);
  const groups = await Promise.all(
    roots.map(async (root) => prefixAggregates(root, roots.length, await analyze(root))),
  );
  return groups.flat();
}

function prefixAggregates(root: string, rootCount: number, findings: Finding[]): Finding[] {
  return rootCount === 1
    ? findings
    : findings.map((finding) =>
        finding.path === '.' ? { ...finding, identity: `${root}|${finding.identity}` } : finding,
      );
}

export async function runCoupling(options: QualityAreaOptions): Promise<AreaReport> {
  const layout = readLayout();
  const graph = await runDependencyCruiser(options, layout);
  const analyzeCoupling = await policyExport(
    options,
    'languages/typescript/preset/coupling/analyze.mjs',
    'analyzeCoupling',
  );
  const { exceptions, history, layout: layoutPolicy } = readHeadPolicy();
  const findings = await perSourceRoot(options, layout, (root) =>
    normalizeCoupling(
      analyzeCoupling(graph, root, { layout, projectRoot: options.projectRoot }),
      options.analyzerName,
      { exceptions, layout: layoutPolicy },
    ),
  );
  const imports = wantsModuleImports(history)
    ? graphImports(graph, { isSourceFile: layout.isSourceFile, projectRoot: options.projectRoot })
    : undefined;
  return { findings, ...moduleImportsSection(imports, history) };
}

export async function runTestRuntime(options: QualityAreaOptions): Promise<Finding[]> {
  const layout = readLayout();
  const graph = await runDependencyCruiser(options, layout);
  const loadModuleSources = await policyExport(options, TEST_RUNTIME, 'loadModuleSources');
  const analyzeTestRuntime = await policyExport(options, TEST_RUNTIME, 'analyzeTestRuntime');
  const sourceTexts: unknown = await loadModuleSources(graph, options.projectRoot, layout);
  const report = analyzeTestRuntime(graph, {
    layout,
    productionRoots: layout.sourceRoots,
    projectRoot: options.projectRoot,
    sourceTexts,
  });
  return normalizeTestRuntime(
    {
      ...fieldsOf(report),
      findings: listOf(fieldOf(report, 'findings')).map((finding) => ({
        ...fieldsOf(finding),
        sourceHash: wholeFileHash(
          textOf(sourceTextOf(sourceTexts, fieldOf(finding, 'test'))),
          textOf(fieldOf(finding, 'test')),
        ),
      })),
    },
    options.analyzerName,
  );
}

function sourceTextOf(sourceTexts: unknown, file: unknown): unknown {
  return sourceTexts instanceof Map ? (sourceTexts.get(file) ?? '') : '';
}

export async function runStructure(options: QualityAreaOptions): Promise<Finding[]> {
  const analyzeProductionFiles = await policyExport(
    options,
    'languages/typescript/preset/structure/analyze.mjs',
    'analyzeProductionFiles',
  );
  const typed = await runTypedStructure(options);
  const layout = readLayout();
  const functionFindings = await perSourceRoot(options, layout, (root) => {
    const analysis = analyzeProductionFiles(path.join(options.projectRoot, root), root, {
      layout,
      environment: options.environment,
    });
    return [
      ...normalizeStructure(
        withFunctionSourceHashes(analysis, options.projectRoot),
        options.analyzerName,
        [root],
      ),
      ...unparsedSourceNotes(analysis, options.analyzerName),
    ];
  });
  return [
    ...functionFindings,
    ...typescriptStructureProjectFindings({ ...options, baselinePaths: baselinePathsOf(options) }),
    ...typed,
  ];
}

function withSpawnedEntries(config: KnipConfig, projectRoot: string): KnipConfig {
  return {
    ...config,
    entry: [...listOf(fieldOf(config, 'entry')), ...spawnedEntryFiles(projectRoot)],
  };
}

function deadCodeConfig(options: QualityAreaOptions, layout: Layout): KnipConfig {
  return withPackageEntries(
    withProjectKnipConfig(
      withSpawnedEntries(
        layoutKnipConfig(
          knipConfigOf(
            parseReportJson(
              readFileSync(
                path.join(options.policyRoot, 'languages/typescript/preset/defaults/knip.json'),
                'utf8',
              ),
            ),
          ),
          layout,
        ),
        options.projectRoot,
      ),
    ),
    {
      projectRoot: options.projectRoot,
      layout,
      environment: options.environment,
    },
  );
}

export async function runDeadCode(options: QualityAreaOptions): Promise<Finding[]> {
  const layout = readLayout();
  const { normal, testOnly, testOnlyOutcomes } = await runsWithLoadedFiles(
    options,
    deadCodeConfig(options, layout),
    loadedFolders(options, layout),
  );
  const isRootListed = rootListedConfigDependency(options.projectRoot);
  const isLoadedByName = loadedByName(options, layout, unusedFilesOf(normal));
  const isCalledFromGradle = calledFromGradle(options.projectRoot);
  return [
    ...normalizeDeadCode(
      withDeadCodeSourceHashes(normal, options.projectRoot),
      options.analyzerName,
      { exceptions: readHeadPolicy().exceptions },
    ).filter((finding) => !(isRootListed(finding) || isLoadedByName(finding))),
    ...testOnly.findings(normal, testOnlyOutcomes),
  ].filter((finding) => !isCalledFromGradle(finding));
}
