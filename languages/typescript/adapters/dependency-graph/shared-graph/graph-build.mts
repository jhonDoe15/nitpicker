import type { SpawnSyncReturns } from 'node:child_process';
import { TransientBuildError } from '../../../../../core/tooling/build-once/build-once.mts';
import { spawnSyncWithOutputFile } from '../../../../../core/tooling/output-file/output-file.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import {
  type ProcessResult,
  describeProcessEnd,
} from '../../../../../shared/processes/process-failure.mts';
import {
  RUN_ALONE_STATUS,
  type RunHostAnswer,
  hasRunHosts,
  runOnRunHost,
} from '../../../../../shared/processes/run-hosts/run-host-client.mts';
import { isAnalyzerHost } from '../../../../../shared/processes/run-hosts/analyzer-host-process.mts';
import { graphRunInProcess } from './graph-here.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { MAX_GRAPH_OUTPUT_BYTES } from '../cruiser/compact-graph.mts';
import {
  GRAPH_ENTRY,
  type GraphEntryRequest,
  cruiserNodeArguments,
  reportSkippedFiles,
  withGraphRequestFile,
} from '../cruiser/cruiser-process.mts';

export type GraphRun = Pick<SpawnSyncReturns<string>, 'stdout' | 'stderr' | 'error'> &
  ProcessResult;

export type GraphHost = typeof runOnRunHost;

const TOOL = 'dependency-cruiser';

function spawnedRun(projectRoot: string, requestFile: string): GraphRun {
  return spawnSyncWithOutputFile(
    process.execPath,
    [...cruiserNodeArguments(), GRAPH_ENTRY, requestFile],
    {
      cwd: projectRoot,
      encoding: 'utf8',
      maxBuffer: MAX_GRAPH_OUTPUT_BYTES,
      timeout: TOOL_RUN_CEILING_MS,
    },
  );
}

function hostedRunOf(answer: RunHostAnswer): GraphRun {
  if (answer.status === undefined && answer.signal === undefined) {
    throw new TransientBuildError(`${TOOL} failed on the run's host: ${answer.stderr.trim()}`);
  }
  return {
    status: answer.status,
    signal: answer.signal,
    stdout: answer.stdout,
    stderr: answer.stderr,
  };
}

function answeredByHost(answer: RunHostAnswer | undefined): answer is RunHostAnswer {
  return answer !== undefined && answer.status !== RUN_ALONE_STATUS && answer.signal === undefined;
}

async function hostedOrSpawnedRun(
  projectRoot: string,
  requestFile: string,
  host: GraphHost,
): Promise<GraphRun> {
  const answer = await host({
    script: GRAPH_ENTRY,
    args: [requestFile],
    cwd: projectRoot,
    env: process.env,
    timeoutMs: TOOL_RUN_CEILING_MS,
  });
  return answeredByHost(answer) ? hostedRunOf(answer) : spawnedRun(projectRoot, requestFile);
}

function parseJson(text: string): { readonly value: unknown } | { readonly error: unknown } {
  try {
    const value: unknown = JSON.parse(text);
    return { value };
  } catch (error) {
    return { error };
  }
}

function assertCruised(result: GraphRun): void {
  if (result.error !== undefined) {
    throw result.error;
  }
  if (typeof result.signal === 'string') {
    throw new TransientBuildError(describeProcessEnd(TOOL, result));
  }
  if (
    !(result.status === 0 || result.status === 1) ||
    (result.status === 1 && 'error' in parseJson(result.stdout))
  ) {
    throw new Error(describeProcessEnd(TOOL, result));
  }
}

function graphRun(request: GraphEntryRequest, host: GraphHost): Promise<GraphRun> {
  if (isAnalyzerHost() && !hasRunHosts(process.env)) {
    return graphRunInProcess(request);
  }
  return withGraphRequestFile(request, (requestFile) =>
    hostedOrSpawnedRun(request.projectRoot, requestFile, host),
  );
}

/** A graph lists its modules, and the answer for its checks only counts them. */
function moduleCount(modules: unknown): number {
  return typeof modules === 'number' ? modules : listOf(modules).length;
}

/**
 * Builds one graph on one of the run's hosts, which keep dependency-cruiser loaded for the next package. A run
 * without hosts builds it in the analyzer host that asks, and otherwise, or when no host could finish it, in a graph
 * child of its own.
 */
export async function builtGraphText(
  request: GraphEntryRequest,
  host: GraphHost = runOnRunHost,
): Promise<string> {
  const result = await graphRun(request, host);
  assertCruised(result);
  reportSkippedFiles(result.stderr, () =>
    moduleCount(fieldOf(JSON.parse(result.stdout), 'modules')),
  );
  return result.stdout;
}
