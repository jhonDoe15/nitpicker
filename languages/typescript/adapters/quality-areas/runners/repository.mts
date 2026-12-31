import type { Finding } from '../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import { loadGraphReport } from '../../dependency-graph/project-dependency-graph.mts';
import {
  parseReportJson,
  policyExport,
  projectModulesRequest,
  runDependencyCruiser,
} from '../typed/tooling.mts';
import { normalizeBaselineExpansions } from '../reporting/repository.mts';
import { existsSync, readFileSync } from 'node:fs';
import { containedPath } from '../../../../../core/fix/tool-steps/paths/contained-path.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { readHeadPolicy, readLayout } from '../../../preset/head-policy.mts';
import { graphImports } from '../typed/repository.mts';
import { hash } from '../../../../../shared/rules/finding-parts.mts';
import {
  moduleImportsSection,
  wantsModuleImports,
} from '../../../../../shared/history/co-change/dependencies/module-imports.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';

const CODING_STANDARDS = 'languages/typescript/preset/coding-standards/check.mjs';

async function standardsSignals(options: QualityAreaOptions): Promise<readonly unknown[]> {
  const collectSignals = await policyExport(options, CODING_STANDARDS, 'collectSignals');
  const collectArchitectureSignals = await policyExport(
    options,
    CODING_STANDARDS,
    'collectArchitectureSignals',
  );
  const { projectRoot, beside } = options;
  const linting = Promise.resolve(collectSignals(projectRoot, undefined, beside));
  await (beside === undefined ? linting : Promise.race([beside.told, linting]));
  const architecture = listOf(collectArchitectureSignals(projectRoot));
  return [...listOf(await linting), ...architecture];
}

export async function runCodingStandards(options: QualityAreaOptions): Promise<Finding[]> {
  const compareSignals = await policyExport(options, CODING_STANDARDS, 'compareSignals');
  const baselineRelativePath = options.legacyInventory;
  const baseline = readOptionalBaseline(options.projectPolicyRoot, baselineRelativePath);
  const collected = await standardsSignals(options);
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

/** The report of the engine, with the imports of the modules when the history rule asks for them. */
export async function couplingReport(options: QualityAreaOptions): Promise<string> {
  const layout = readLayout();
  const { history } = readHeadPolicy();
  const report = await loadGraphReport(
    projectModulesRequest(options, layout),
    options.analyzerName,
  );
  if (!wantsModuleImports(history)) {
    return report;
  }
  const { isSourceFile } = layout;
  const imports = graphImports(await runDependencyCruiser(options, layout), {
    isSourceFile,
    projectRoot: options.projectRoot,
  });
  const section = moduleImportsSection(imports, history);
  return `${JSON.stringify({ ...fieldsOf(JSON.parse(report)), ...section })}\n`;
}

export function testRuntimeReport(options: QualityAreaOptions): Promise<string> {
  return loadGraphReport(projectModulesRequest(options, readLayout()), options.analyzerName);
}
