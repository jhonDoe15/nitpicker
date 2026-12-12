import { existsSync, readdirSync } from 'node:fs';
import { mkdir, rm } from 'node:fs/promises';
import { containedPath } from '../../../../../core/fix/tool-steps/paths/contained-path.mts';
import { ESLint } from 'eslint';
import { replayEngineFindingsFrom } from '../../../../../shared/engine/engine-findings-file.mts';
import { nativeConfigFlags } from '../../../adapters/lint-engine/compatibility/native-config.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { type FixReplay, fixReplay } from '../fix-replay.mts';
import {
  exists,
  isAlive,
  type LintReply,
  type LintRequest,
  pollUntil,
  readRequest,
  replyPath,
  requestId,
  requestPath,
  writeAtomically,
} from '../worker-files.mts';

const CONFIG_PROBE = 'nitpicker-fix-pass.ts';

export type Worker = {
  readonly directory: string;
  readonly owner: number;
  readonly eslint: Pick<ESLint, 'calculateConfigForFile' | 'lintFiles'>;
  readonly replay: FixReplay;
  readonly replayFailed: (error: unknown) => void;
};

export function replayFailureText(error: unknown): string {
  return `The engine replay failed, so this pass runs every rule in JavaScript: ${String(error)}\n`;
}

async function replayed(worker: Worker, files: readonly string[], directory: string) {
  try {
    return await worker.replay(files, directory);
  } catch (error) {
    worker.replayFailed(error);
    return undefined;
  }
}

function failure(error: unknown): LintReply {
  const detail = error instanceof Error ? (error.stack ?? error.message) : String(error);
  return { status: 2, stdout: '', stderr: `Oops! Something went wrong! :(\n\n${detail}\n` };
}

async function linted(worker: Worker, { files }: LintRequest, id: string): Promise<LintReply> {
  const directory = containedPath(worker.directory, `pass-${id}`);
  try {
    await mkdir(directory);
    await worker.eslint.calculateConfigForFile(CONFIG_PROBE);
    replayEngineFindingsFrom(await replayed(worker, files, directory));
    const results = await worker.eslint.lintFiles([...files]);
    const errors = results.some((result) => result.errorCount + result.fatalErrorCount > 0);
    return { status: errors ? 1 : 0, stdout: JSON.stringify(results), stderr: '' };
  } catch (error) {
    return failure(error);
  } finally {
    replayEngineFindingsFrom(undefined);
    await rm(directory, { recursive: true, force: true });
  }
}

function nextRequest(directory: string): string | undefined {
  return readdirSync(directory)
    .map(requestId)
    .find((id) => id !== undefined);
}

async function answered(worker: Worker, file: string, id: string): Promise<LintReply> {
  try {
    const request = readRequest(file);
    await rm(file);
    return await linted(worker, request, id);
  } catch (error) {
    await rm(file, { force: true });
    return failure(error);
  }
}

function serving({ directory, owner }: Worker): boolean {
  return existsSync(directory) && isAlive(owner);
}

async function serveNext(worker: Worker): Promise<void> {
  const id = nextRequest(worker.directory);
  if (id === undefined) {
    return;
  }
  const reply = await answered(worker, requestPath(worker.directory, id), id);
  if (await exists(worker.directory)) {
    writeAtomically(replyPath(worker.directory, id), reply);
  }
}

export function serve(worker: Worker): Promise<true> {
  return pollUntil(async () => {
    if (!serving(worker)) {
      return true;
    }
    await serveNext(worker);
    return undefined;
  });
}

export function workerOf(
  argv: readonly string[],
  cwd: string,
  environment: Environment,
): Omit<Worker, 'replayFailed'> {
  const [directory = '', configPath = '', owner = ''] = argv;
  return {
    directory,
    owner: Number(owner),
    eslint: new ESLint({
      cwd,
      overrideConfigFile: configPath,
      flags: nativeConfigFlags(configPath),
      warnIgnored: false,
    }),
    replay: fixReplay(cwd, environment),
  };
}
