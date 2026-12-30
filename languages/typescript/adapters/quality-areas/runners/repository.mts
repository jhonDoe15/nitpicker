import type { Finding } from '../../static-checks/shared.mts';
import type { AreaReport, QualityAreaOptions } from '../typed/area-types.mts';
import { parseReportJson, policyExport, runDependencyCruiser } from '../typed/tooling.mts';
import {
  normalizeBaselineExpansions,
  normalizeCoupling,
  normalizeTestRuntime,
} from '../reporting/repository.mts';
import { existsSync, readFileSync } from 'node:fs';
import { containedPath } from '../../../../../core/fix/tool-steps/paths/contained-path.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { readHeadPolicy, readLayout } from '../../../preset/head-policy.mts';
import { graphImports } from '../typed/repository.mts';
import { perSourceRoot } from '../typed/source-roots.mts';
import { hash } from '../../../../../shared/rules/finding-parts.mts';
import {
  moduleImportsSection,
  wantsModuleImports,
} from '../../../../../shared/history/co-change/dependencies/module-imports.mts';
import { wholeFileHash } from '../hashing/whole-file-hash.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';

const CODING_STANDARDS = 'languages/typescript/preset/coding-standards/check.mjs';
const TEST_RUNTIME = 'languages/typescript/preset/test-runtime/analyze.mjs';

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
