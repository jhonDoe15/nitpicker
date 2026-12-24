import { readFileSync, statSync, writeFileSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { messageOf, parseJson } from '../../../../../shared/values/readers.mts';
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
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { runOnRunHost } from '../../../../../shared/processes/run-hosts/run-host-client.mts';
import { runNodeTool } from '../typed/tooling.mts';
import {
  type KnipLayer,
  layeredKnipConfig,
  withoutTemporaryFiles,
  writtenKnipConfig,
} from './knip-layers.mts';
import { KNIP_JSON_REPORTER_VARIABLE } from './knip-reporter.mts';
import { engineKnipReports } from './engine/engine-reports.mts';
import { SPENT_HOST_STATUS } from './runs/scope/process-marks.mts';

const hasEncodedRegExp: (value: KnipConfig) => boolean = untypedHasEncodedRegExp;
const revivedExpression: (value: KnipConfig) => string = untypedRevivedExpression;
const projectToolLayer: (
  tool: string,
  settings: ToolSettings | undefined,
) => KnipLayer | undefined = untypedProjectToolLayer;

const RUNS_ENTRY = fileURLToPath(checkoutModuleUrl(new URL('runs/knip-runs.mjs', import.meta.url)));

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

function knipPaths(options: QualityAreaOptions): { dist: string; jsonReporter: string } {
  const bin = toolBinaryPath('knip', { projectRoot: options.liveProjectRoot, bin: 'bin/knip.js' });
  const dist = path.join(path.dirname(bin), '..', 'dist');
  return { dist, jsonReporter: path.join(dist, 'reporters', 'json.js') };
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

type KnipHost = typeof runOnRunHost;

export type KnipProcesses = { readonly run?: RunKnip; readonly host?: KnipHost };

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
    return new Error(messageOf(error), { cause: error });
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

const REPORTED_STATUSES = new Set<number | undefined>([0, SPENT_HOST_STATUS]);

function completeOutcomes(group: readonly KnipRunFiles[]): readonly KnipOutcome[] | undefined {
  const outcomes = group.map(({ report }) => outcomeOf(report, ''));
  return outcomes.some((outcome) => outcome instanceof Error) ? undefined : outcomes;
}

async function reportedOnHost(
  { projectRoot }: QualityAreaOptions,
  request: { readonly arguments_: readonly string[]; readonly environment: Environment },
  { group, host }: { group: readonly KnipRunFiles[]; host: KnipHost },
): Promise<readonly KnipOutcome[] | undefined> {
  const answer = await host({
    script: RUNS_ENTRY,
    args: request.arguments_,
    cwd: projectRoot,
    env: { ...process.env, ...request.environment },
    timeoutMs: TOOL_RUN_CEILING_MS,
  });
  if (answer !== undefined && answer.status === undefined && answer.signal === undefined) {
    throw new Error(`knip failed on the run's host: ${answer.stderr.trim()}`);
  }
  return REPORTED_STATUSES.has(answer?.status) ? completeOutcomes(group) : undefined;
}

async function groupOutcomes(
  options: QualityAreaOptions,
  group: readonly KnipRunFiles[],
  { run = runNodeTool, host = runOnRunHost }: KnipProcesses,
): Promise<readonly KnipOutcome[]> {
  const knip = knipPaths(options);
  const request = {
    arguments_: [knip.dist, ...group.flatMap((files) => [files.config, files.report])],
    environment: { [KNIP_JSON_REPORTER_VARIABLE]: knip.jsonReporter },
  };
  const hosted = await reportedOnHost(options, request, { group, host });
  if (hosted !== undefined) {
    return hosted;
  }
  await Promise.all(group.map(({ report }) => rm(report, { force: true })));
  const result = run({
    ...request,
    options,
    absoluteToolPath: RUNS_ENTRY,
    acceptedStatuses: [0, 1],
  });
  const printed = [result.stdout, result.stderr ?? ''].join('\n');
  return group.map((files) => outcomeOf(files.report, printed));
}

export async function knipReports(
  options: QualityAreaOptions,
  configs: readonly KnipConfig[],
  processes: KnipProcesses = {},
): Promise<readonly KnipOutcome[]> {
  const root = await mkdtemp(path.join(runTemporaryFolder(), 'nitpicker-knip-report-'));
  trackTemporaryPath(root);
  try {
    const runs = writtenRuns(root, configs);
    const answered = await engineKnipReports({
      projectRoot: options.projectRoot,
      configFiles: runs.map(({ config }) => config),
      environment: options.environment,
    });
    return answered ?? (await groupOutcomes(options, runs, processes));
  } finally {
    await rm(root, { recursive: true, force: true });
    untrackTemporaryPath(root);
  }
}
