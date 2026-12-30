import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { type EngineRun, runEngine } from '../../../../../../shared/engine/engine-run.mts';
import { noteEngineNotice } from '../../../../../../shared/engine/notices/notice-scope.mts';
import {
  type Environment,
  requiredSwitchCheck,
} from '../../../../../../shared/processes/environment.mts';
import { checkoutModuleUrl } from '../../../../../../shared/paths/checkout-module.mts';
import {
  fieldOf,
  listOf,
  messageOf,
  parseJson,
  textsOf,
} from '../../../../../../shared/values/readers.mts';
import type { KnipReport } from '../../../../preset/unused-api/test-only/typed/knip-types.mts';

const COMMAND = 'typescript-knip-report';
const SWITCH = 'NITPICKER_DEAD_CODE_ENGINE';
const TIME_LIMIT_MS = 10 * 60 * 1000;
const SAID_LIMIT = 2000;
const VALUES_ENTRY = fileURLToPath(
  checkoutModuleUrl(new URL('config-values.mjs', import.meta.url)),
);

const checkNotRequired = requiredSwitchCheck(SWITCH);

type ReportRequest = {
  readonly projectRoot: string;
  readonly configFiles: readonly string[];
  readonly environment: Environment;
  readonly knipDist: string;
  readonly loadedFile?: string;
};

type Reports = { readonly reports: readonly KnipReport[]; readonly loaded: readonly string[] };

type Answer = { readonly found: Reports | undefined } | { readonly waitsFor: readonly string[] };

const FROM_KNIP: Answer = { found: undefined };

function isReportList(value: unknown, count: number): value is KnipReport[] {
  return (
    Array.isArray(value) &&
    value.length === count &&
    value.every((report) => Array.isArray(fieldOf(report, 'issues')))
  );
}

function noteKnip(reason: string): void {
  noteEngineNotice({
    step: 'dead-code',
    tool: 'dead-code',
    label: 'knip',
    unchecked: 'The dead code checks',
    reason,
    failed: false,
    ranInstead: true,
  });
}

function giveToKnip(environment: Environment, reason: string, cause?: unknown): Answer {
  checkNotRequired(environment, reason, cause);
  noteKnip(reason);
  return FROM_KNIP;
}

function readAnswer(stdout: string, { configFiles, environment }: ReportRequest): Answer {
  let answer: unknown;
  try {
    answer = parseJson(stdout);
  } catch (error) {
    return giveToKnip(environment, `${COMMAND} wrote no JSON: ${messageOf(error)}`, error);
  }
  const waitsFor = listOf(fieldOf(answer, 'configs')).map(String);
  if (waitsFor.length > 0) {
    return { waitsFor };
  }
  const handBack = fieldOf(answer, 'handBack');
  if (Array.isArray(handBack)) {
    noteKnip(`the engine does not read ${handBack.map(String).join(', ')} as knip does`);
    return FROM_KNIP;
  }
  const reports = fieldOf(answer, 'reports');
  return isReportList(reports, configFiles.length)
    ? { found: { reports, loaded: textsOf(fieldOf(answer, 'loaded')) } }
    : giveToKnip(environment, `${COMMAND} gave no report for each config`);
}

function endOf(command: string, { status, stderr }: EngineRun): string {
  const said = stderr.trim().slice(-SAID_LIMIT);
  const ended =
    status === undefined ? 'ended without a status' : `ended with status ${String(status)}`;
  return [`${command} ${ended}`, said].filter((part) => part !== '').join(': ');
}

async function askEngine(
  binary: string,
  request: ReportRequest,
  values: readonly string[],
): Promise<Answer> {
  const configs = request.configFiles.flatMap((file) => ['--config', file]);
  const loaded = request.loadedFile === undefined ? [] : ['--loaded', request.loadedFile];
  const run = await runEngine(
    [COMMAND, '--dir', request.projectRoot, ...configs, ...loaded, ...values],
    { binary, timeoutMs: TIME_LIMIT_MS },
  );
  return run.status === 0
    ? readAnswer(run.stdout, request)
    : giveToKnip(request.environment, endOf(COMMAND, run));
}

async function answerWithValues(
  binary: string,
  request: ReportRequest,
  files: readonly string[],
): Promise<Answer> {
  const [first = ''] = request.configFiles;
  const out = `${first}.values.json`;
  const run = await runEngine([VALUES_ENTRY, request.knipDist, out, ...files], {
    binary: process.execPath,
    cwd: request.projectRoot,
    environment: request.environment,
    timeoutMs: TIME_LIMIT_MS,
  });
  return run.status === 0
    ? await askEngine(binary, request, ['--values', out])
    : giveToKnip(request.environment, endOf(`loading ${files.join(', ')}`, run));
}

/**
 * One report per config, `undefined` when knip has to answer. With a `loadedFile` of loaders, the files that the used
 * ones load are entries of the one config, and `loaded` names those loaders.
 */
export async function engineKnipReports(request: ReportRequest): Promise<Reports | undefined> {
  const { configFiles, environment } = request;
  const isReadable = configFiles.every((file) => path.extname(file) === '.json');
  if (environment[SWITCH] === 'off' || !isReadable) {
    return undefined;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkNotRequired(environment, 'there is no engine binary');
    return undefined;
  }
  const first = await askEngine(binary, request, []);
  const answer =
    'waitsFor' in first ? await answerWithValues(binary, request, first.waitsFor) : first;
  if ('waitsFor' in answer) {
    noteKnip(`the engine still waits for the values of ${answer.waitsFor.join(', ')}`);
    return undefined;
  }
  return answer.found;
}
