import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';
import { toolBinaryPath, trackTemporaryPath, untrackTemporaryPath } from '../../typed/tooling.mts';
import {
  hasEncodedRegExp as untypedHasEncodedRegExp,
  revivedExpression as untypedRevivedExpression,
} from '../../../preset/project-tools/config-values.mts';
import { projectToolLayer as untypedProjectToolLayer } from '../../../preset/project-tools/project-tool-policy.mts';
import { KNIP_TOOL } from '../../../preset/project-tools/project-config-files.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import type { KnipConfig } from '../typed/policy.mts';
import type { KnipReport } from '../../../preset/unused-api/test-only/typed/knip-types.mts';
import type { ToolSettings } from '../../../preset/typed/head-policy-types.mts';
import { readHeadPolicy } from '../../typed/head-policy.mts';
import { runNodeTool } from '../typed/tooling.mts';
import {
  type KnipLayer,
  layeredKnipConfig,
  withoutTemporaryFiles,
  writtenKnipConfig,
} from './knip-layers.mts';
import { KNIP_JSON_REPORTER_VARIABLE } from './knip-reporter.mts';

const hasEncodedRegExp: (value: KnipConfig) => boolean = untypedHasEncodedRegExp;
const revivedExpression: (value: KnipConfig) => string = untypedRevivedExpression;
const projectToolLayer: (
  tool: string,
  settings: ToolSettings | undefined,
) => KnipLayer | undefined = untypedProjectToolLayer;

const MANIFEST_GUARD = checkoutModuleUrl(new URL('manifest-guard.mjs', import.meta.url)).href;
const FILE_REPORTER = fileURLToPath(
  checkoutModuleUrl(new URL('knip-reporter.mjs', import.meta.url)),
);
const RUNS_ENTRY = fileURLToPath(checkoutModuleUrl(new URL('runs/knip-runs.mjs', import.meta.url)));

function manifestGuard(manifestPath: string): string {
  const source = [
    `import { guardKnipManifest } from ${JSON.stringify(MANIFEST_GUARD)};`,
    `guardKnipManifest(${JSON.stringify(manifestPath)});`,
  ].join('\n');
  return `data:text/javascript,${encodeURIComponent(source)}`;
}
function isKnipReport(value: unknown): value is KnipReport {
  return typeof value === 'object' && value !== null;
}

function readKnipReport(reportFile: string, logged: string): KnipReport {
  if (statSync(reportFile, { throwIfNoEntry: false })?.isFile() !== true) {
    const output = logged.trim();
    throw new Error(`knip wrote no report${output.length === 0 ? '' : `; it printed: ${output}`}`);
  }
  const report = parseJson(readFileSync(reportFile, 'utf8'));
  if (!isKnipReport(report)) {
    throw new TypeError('knip did not report a JSON object');
  }
  return report;
}

function knipPaths(options: QualityAreaOptions): { cli: string; jsonReporter: string } {
  const bin = toolBinaryPath('knip', { projectRoot: options.liveProjectRoot, bin: 'bin/knip.js' });
  const dist = path.join(path.dirname(bin), '..', 'dist');
  return { cli: path.join(dist, 'cli.js'), jsonReporter: path.join(dist, 'reporters', 'json.js') };
}
const CONFIG_BASENAME = '.nitpicker-diff-knip';

export function withProjectKnipConfig(config: KnipConfig): KnipConfig {
  return layeredKnipConfig(config, projectToolLayer(KNIP_TOOL, readHeadPolicy().tools['knip']));
}

export function knipConfigFile(
  projectRoot: string,
  config: KnipConfig,
  basename = CONFIG_BASENAME,
): { path: string; text: string } {
  const written = withoutTemporaryFiles(writtenKnipConfig(config));
  return hasEncodedRegExp(written)
    ? {
        path: path.join(projectRoot, `${basename}.mjs`),
        text: `export default ${revivedExpression(written)};\n`,
      }
    : {
        path: path.join(projectRoot, `${basename}.json`),
        text: `${JSON.stringify(written, null, 2)}\n`,
      };
}

type RunKnip = (request: Parameters<typeof runNodeTool>[0]) => {
  readonly stdout: string;
  readonly stderr?: string;
};

export type KnipOutcome = KnipReport | Error;

export function knipReportOf(outcome: KnipOutcome | undefined): KnipReport {
  if (outcome === undefined) {
    throw new Error('knip gave no report');
  }
  if (outcome instanceof Error) {
    throw outcome;
  }
  return outcome;
}

function outcomeOf(reportFile: string, printed: string): KnipOutcome {
  try {
    return readKnipReport(reportFile, printed);
  } catch (error) {
    return error instanceof Error ? error : new Error(String(error), { cause: error });
  }
}

type KnipRunFiles = { readonly config: string; readonly report: string };

function writtenRuns(root: string, configs: readonly KnipConfig[]): KnipRunFiles[] {
  return configs.map((config, index) => {
    const name = `${CONFIG_BASENAME}-${String(index)}`;
    const file = knipConfigFile(root, config, name);
    writeFileSync(file.path, file.text);
    return { config: file.path, report: path.join(root, `${name}.report.json`) };
  });
}

type RuntimeVersions = Readonly<Record<string, string | undefined>>;

export function knipRunGroups<Run>(
  runs: readonly Run[],
  versions: RuntimeVersions = process.versions,
): Run[][] {
  return versions['deno'] === undefined && versions['bun'] === undefined
    ? [[...runs]]
    : runs.map((run) => [run]);
}

function groupOutcomes(
  options: QualityAreaOptions,
  group: readonly KnipRunFiles[],
  run: RunKnip,
): KnipOutcome[] {
  const knip = knipPaths(options);
  const result = run({
    options,
    absoluteToolPath: RUNS_ENTRY,
    nodeArguments: ['--import', manifestGuard(path.join(options.projectRoot, 'package.json'))],
    arguments_: [
      knip.cli,
      FILE_REPORTER,
      ...group.flatMap((files) => [files.config, files.report]),
    ],
    environment: { [KNIP_JSON_REPORTER_VARIABLE]: knip.jsonReporter },
    acceptedStatuses: [0, 1],
  });
  const printed = [result.stdout, result.stderr ?? ''].join('\n');
  return group.map((files) => outcomeOf(files.report, printed));
}

export function knipReports(
  options: QualityAreaOptions,
  configs: readonly KnipConfig[],
  run: RunKnip = runNodeTool,
): KnipOutcome[] {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-knip-report-'));
  trackTemporaryPath(root);
  try {
    return knipRunGroups(writtenRuns(root, configs)).flatMap((group) =>
      groupOutcomes(options, group, run),
    );
  } finally {
    rmSync(root, { recursive: true, force: true });
    untrackTemporaryPath(root);
  }
}
