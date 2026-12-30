import { closeSync, openSync, writeFileSync } from 'node:fs';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { NOT_FOUND, runEngine } from '../../../../../shared/engine/engine-run.mts';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import {
  compactJsonLines,
  writePieces,
} from '../../../../../shared/values/json/pieces/json-pieces.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import {
  existingRoots,
  filesUnderRoot,
} from '../../../preset/layout/code-files/project-code-files.mts';
import { withTypeScriptHint } from '../../hints/tool-failure-hint.mts';
import type { AdapterOutput } from '../output/adapter-output.mts';

export type EngineRunner = {
  /** The runner's name in the engine. */
  readonly runner: string;
  readonly analyzerName: string;
  readonly projectRoot: string;
  readonly liveProjectRoot: string;
  readonly environment: Environment;
  readonly failurePrefix: string;
  /** Works out, by name, what the engine cannot: what evaluating the project's own code gives. */
  readonly facts?: () => Readonly<Record<string, unknown>>;
};

const ENGINE_PREFIX = /^nitpicker-engine: /u;

function writeListing(file: string, projectRoot: string, roots: readonly string[]): void {
  const existing = existingRoots(projectRoot, roots);
  const listing = {
    all: filesUnderRoot(projectRoot, '.'),
    roots: Object.fromEntries(existing.map((root) => [root, filesUnderRoot(projectRoot, root)])),
    missing: roots.filter((root) => !existing.includes(root)),
  };
  const descriptor = openSync(file, 'w');
  try {
    writePieces(compactJsonLines(listing), (text) => {
      writeFileSync(descriptor, text);
    });
  } finally {
    closeSync(descriptor);
  }
}

function writeRequest(
  folder: string,
  {
    runner,
    analyzerName: analyzer,
    projectRoot,
    liveProjectRoot,
    environment,
    facts = () => ({}),
  }: EngineRunner,
): string {
  const files = path.join(folder, 'files.json');
  const request = path.join(folder, 'request.json');
  const policy = environment[HEAD_POLICY_ENV];
  const { graphRoots } = readLayout(environment);
  writeListing(files, projectRoot, graphRoots);
  writeFileSync(
    request,
    JSON.stringify({
      runner,
      analyzer,
      projectRoot,
      liveProjectRoot,
      ...(policy === undefined || policy === '' ? {} : { policy }),
      files,
      facts: facts(),
    }),
  );
  return request;
}

async function engineReport(folder: string, options: EngineRunner): Promise<string> {
  const { environment } = options;
  const binary = findEngine(environment);
  if (binary === undefined) {
    throw new Error(NOT_FOUND.stderr);
  }
  const out = path.join(folder, 'report.json');
  const { status, stderr } = await runEngine(
    ['typescript-runner', '--request', writeRequest(folder, options), '--out', out],
    { binary, environment, timeoutMs: TOOL_RUN_CEILING_MS },
  );
  if (status !== 0) {
    const said = stderr.trim().replace(ENGINE_PREFIX, '');
    throw new Error(said === '' ? `the engine ended with status ${String(status)}` : said);
  }
  return readFile(out, 'utf8');
}

/** Runs a runner that is part of the engine and hands its report on as the engine wrote it. */
export async function writeEngineReport(
  options: EngineRunner,
  output: AdapterOutput,
): Promise<number> {
  const folder = await mkdtemp(
    path.join(runTemporaryFolder(options.environment), 'nitpicker-run-'),
  );
  try {
    output.stdout.write(await engineReport(folder, options));
    return 0;
  } catch (failure) {
    output.stderr.write(`${options.failurePrefix}: ${withTypeScriptHint(failure).message}\n`);
    return 2;
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}
