import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { fieldOf, optionalText } from '../../../../../shared/values/readers.mts';
import { writeProjectRequest } from '../../typed/engine-report/engine-report.mts';

type CheckedProject = { readonly projectRoot: string; readonly liveProjectRoot: string };

/** The checks of a graph by the analyzer that reports them. The engine does them all in the call that makes it. */
const CHECKS = new Map([
  ['dependency-architecture', 'architecture'],
  ['coupling', 'coupling'],
  ['entry-points', 'entry-points'],
  ['test-runtime', 'test-runtime'],
]);
const GRAPH_FILE = 'graph.json';

/** Where the graph is kept that the checks of this file are for. */
export function graphFileBeside(checks: string): string {
  return path.join(path.dirname(checks), GRAPH_FILE);
}

function reportFile(folder: string, analyzer: string): string {
  return path.join(folder, `${analyzer}.json`);
}

/** Writes which checks the graph is for, with what they need to know of the project, and says which file it is. */
export function writeChecks(
  folder: string,
  project: CheckedProject,
  environment: Environment = process.env,
): string {
  const file = path.join(folder, 'checks.json');
  const reports = [...CHECKS].map(([analyzer, check]) => ({
    check,
    analyzer,
    out: reportFile(folder, analyzer),
  }));
  const request = writeProjectRequest(folder, {
    ...project,
    runner: 'dependency-graph',
    analyzerName: 'dependency-graph',
    environment,
  });
  writeFileSync(
    file,
    JSON.stringify({ project: request, reports, graph: graphFileBeside(file) }),
  );
  return file;
}

/** The report of the analyzer, as the engine wrote it. */
export function readReport(folder: string, told: unknown, analyzer: string): string {
  const failure = optionalText(fieldOf(fieldOf(told, 'failed'), analyzer));
  if (failure !== undefined) {
    throw new Error(failure);
  }
  return readFileSync(reportFile(folder, analyzer), 'utf8');
}

export function readGraph(folder: string): unknown {
  const graph: unknown = JSON.parse(readFileSync(path.join(folder, GRAPH_FILE), 'utf8'));
  return graph;
}

export async function inTemporaryFolder<Result>(
  use: (folder: string) => Promise<Result>,
): Promise<Result> {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-checked-graph-'));
  try {
    return await use(folder);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
