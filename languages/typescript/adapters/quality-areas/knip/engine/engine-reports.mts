import path from 'node:path';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { runEngine } from '../../../../../../shared/engine/engine-run.mts';
import { noteEngineNotice } from '../../../../../../shared/engine/notices/notice-scope.mts';
import {
  type Environment,
  requiredSwitchCheck,
} from '../../../../../../shared/processes/environment.mts';
import { fieldOf, messageOf, parseJson } from '../../../../../../shared/values/readers.mts';
import type { KnipReport } from '../../../../preset/unused-api/test-only/typed/knip-types.mts';

const COMMAND = 'typescript-knip-report';
const SWITCH = 'NITPICKER_DEAD_CODE_ENGINE';
const TIME_LIMIT_MS = 10 * 60 * 1000;
const SAID_LIMIT = 2000;

const checkNotRequired = requiredSwitchCheck(SWITCH);

type ReportRequest = {
  readonly projectRoot: string;
  readonly configFiles: readonly string[];
  readonly environment: Environment;
};

function isReportList(value: unknown, count: number): value is KnipReport[] {
  return (
    Array.isArray(value) &&
    value.length === count &&
    value.every((report) => Array.isArray(fieldOf(report, 'issues')))
  );
}

function giveToKnip(environment: Environment, reason: string, cause?: unknown): void {
  checkNotRequired(environment, reason, cause);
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

function readAnswer(
  stdout: string,
  { configFiles, environment }: ReportRequest,
): readonly KnipReport[] | undefined {
  let answer: unknown;
  try {
    answer = parseJson(stdout);
  } catch (error) {
    giveToKnip(environment, `${COMMAND} wrote no JSON: ${messageOf(error)}`, error);
    return undefined;
  }
  if (Array.isArray(fieldOf(answer, 'handBack'))) {
    return undefined;
  }
  const reports = fieldOf(answer, 'reports');
  if (isReportList(reports, configFiles.length)) {
    return reports;
  }
  giveToKnip(environment, `${COMMAND} gave no report for each config`);
  return undefined;
}

function endOf(status: number | undefined, stderr: string): string {
  const said = stderr.trim().slice(-SAID_LIMIT);
  const ended =
    status === undefined ? 'ended without a status' : `ended with status ${String(status)}`;
  return [`${COMMAND} ${ended}`, said].filter((part) => part !== '').join(': ');
}

export async function engineKnipReports(
  request: ReportRequest,
): Promise<readonly KnipReport[] | undefined> {
  const { projectRoot, configFiles, environment } = request;
  const isReadable = configFiles.every((file) => path.extname(file) === '.json');
  if (environment[SWITCH] === 'off' || !isReadable) {
    return undefined;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkNotRequired(environment, 'there is no engine binary');
    return undefined;
  }
  const { status, stdout, stderr } = await runEngine(
    [COMMAND, '--dir', projectRoot, ...configFiles.flatMap((file) => ['--config', file])],
    { binary, timeoutMs: TIME_LIMIT_MS },
  );
  if (status === 0) {
    return readAnswer(stdout, request);
  }
  giveToKnip(environment, endOf(status, stderr));
  return undefined;
}
