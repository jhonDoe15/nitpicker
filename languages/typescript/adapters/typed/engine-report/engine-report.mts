import { closeSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import path from 'node:path';
import { engineStepRequest } from '../../../../../shared/engine/engine-files.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { NOT_FOUND, runEngine } from '../../../../../shared/engine/engine-run.mts';
import type { NoticeStep } from '../../../../../shared/engine/notices/engine-notices.mts';
import { isUnanswered } from '../../../../../shared/engine/notices/notice-scope.mts';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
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

const parseReport: (text: string) => { readonly findings: readonly Finding[] } = JSON.parse;

/** The findings of a runner that is part of the engine, for a caller that adds its own. */
export function engineFindings(options: ProjectRequest, step: NoticeStep): readonly Finding[] {
  const request = {
    environment: options.environment,
    step,
    argumentsIn: (folder: string) => ['--request', writeProjectRequest(folder, options)],
  };
  const report = engineStepRequest('typescript-runner', request, (out) =>
    parseReport(readFileSync(out, 'utf8')),
  );
  return report === undefined || isUnanswered(report) ? [] : report.findings;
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
