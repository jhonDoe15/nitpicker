import { closeSync, openSync, writeFileSync } from 'node:fs';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { NOT_FOUND, runEngine } from '../../../../../shared/engine/engine-run.mts';
import type { EngineQuestion } from '../../../../../shared/engine/model/engine-answers.mts';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { readJson } from '../../../../../shared/values/json/json-read.mts';
import {
  compactJsonLines,
  writePieces,
} from '../../../../../shared/values/json/pieces/json-pieces.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import {
  existingRoots,
  filesUnderRoot,
} from '../../../preset/layout/code-files/project-code-files.mts';
import { withTypeScriptHint } from '../../hints/tool-failure-hint.mts';
import type { AdapterOutput } from '../output/adapter-output.mts';

/** What the engine has to know of a project before a runner starts. */
export type ProjectRequest = {
  /** The runner's name in the engine. */
  readonly runner: string;
  readonly analyzerName: string;
  readonly projectRoot: string;
  readonly liveProjectRoot: string;
  readonly environment: Environment;
  /** Set for a runner that also looks at the files of the live project. */
  readonly liveListing?: 'wanted';
  /** Works out, by name, what the engine cannot: what evaluating the project's own code gives. */
  readonly facts?: () => Readonly<Record<string, unknown>>;
};

type ReportedRunner = ProjectRequest & { readonly failurePrefix: string };

const ENGINE_PREFIX = /^nitpicker-engine: /u;

function writeInPieces(file: string, value: object): void {
  const descriptor = openSync(file, 'w');
  try {
    writePieces(compactJsonLines(value), (text) => {
      writeFileSync(descriptor, text);
    });
  } finally {
    closeSync(descriptor);
  }
}

function writeListing(file: string, projectRoot: string, roots: readonly string[]): void {
  const existing = existingRoots(projectRoot, roots);
  writeInPieces(file, {
    all: filesUnderRoot(projectRoot, '.'),
    roots: Object.fromEntries(existing.map((root) => [root, filesUnderRoot(projectRoot, root)])),
    missing: roots.filter((root) => !existing.includes(root)),
  });
}

/** Writes the request into the folder and says which file it is. */
export function writeProjectRequest(
  folder: string,
  {
    runner,
    analyzerName: analyzer,
    projectRoot,
    liveProjectRoot,
    environment,
    liveListing,
    facts = () => ({}),
  }: ProjectRequest,
): string {
  const files = path.join(folder, 'files.json');
  const request = path.join(folder, 'request.json');
  const policy = environment[HEAD_POLICY_ENV];
  const { graphRoots } = readLayout(environment);
  writeListing(files, projectRoot, graphRoots);
  const liveFiles = path.join(folder, 'live-files.json');
  const hasLiveFiles = liveListing === 'wanted' && liveProjectRoot !== projectRoot;
  if (hasLiveFiles) {
    writeListing(liveFiles, liveProjectRoot, graphRoots);
  }
  writeInPieces(request, {
    runner,
    analyzer,
    projectRoot,
    liveProjectRoot,
    ...(policy === undefined || policy === '' ? {} : { policy }),
    files,
    ...(hasLiveFiles ? { liveFiles } : {}),
    facts: facts(),
  });
  return request;
}

async function engineReport(folder: string, options: ProjectRequest): Promise<string> {
  const { environment } = options;
  const binary = findEngine(environment);
  if (binary === undefined) {
    throw new Error(NOT_FOUND.stderr);
  }
  const out = path.join(folder, 'report.json');
  const { status, stderr } = await runEngine(
    ['typescript-runner', '--request', writeProjectRequest(folder, options), '--out', out],
    { binary, environment, timeoutMs: TOOL_RUN_CEILING_MS },
  );
  if (status !== 0) {
    const said = stderr.trim().replace(ENGINE_PREFIX, '');
    throw new Error(said === '' ? `the engine ended with status ${String(status)}` : said);
  }
  return readFile(out, 'utf8');
}

type RunnerReport = { readonly findings: readonly Finding[] };

function isReport(value: unknown): value is RunnerReport {
  return Array.isArray(fieldOf(value, 'findings'));
}

/** Asks for the findings of a runner that is part of the engine. */
export function runnerQuestion(options: ProjectRequest): EngineQuestion {
  return {
    command: ['typescript-runner'],
    argumentsIn: (folder) => ['--request', writeProjectRequest(folder, options)],
    read: (answer) => readJson(answer).value,
  };
}

/** The findings in the answer to `runnerQuestion`. */
export function reportedFindings(answer: unknown): readonly Finding[] {
  return isReport(answer) ? answer.findings : [];
}

/** Runs a runner that is part of the engine and hands its report on as the engine wrote it. */
export async function writeEngineReport(
  options: ReportedRunner,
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
