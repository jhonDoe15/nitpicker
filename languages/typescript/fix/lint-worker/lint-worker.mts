import { existsSync, readdirSync } from 'node:fs';
import { mkdir, rm } from 'node:fs/promises';
import { containedPath } from '../../../../core/fix/tool-steps/paths/contained-path.mts';
import { ESLint } from 'eslint';
import {
  ENGINE_FINDINGS_FILE,
  replayEngineFindingsFrom,
} from '../../../../shared/engine/engine-findings-file.mts';
import { isInvokedModule } from '../../adapters/typed/static-checks.mts';
import { nativeConfigFlags } from '../../adapters/lint-engine/compatibility/native-config.mts';
import { type FixReplay, fixReplay } from './fix-replay.mts';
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
} from './worker-files.mts';

type Worker = {
  readonly directory: string;
  readonly owner: number;
  readonly eslint: ESLint;
  readonly replay: FixReplay;
};

function useReplay(file: string | undefined): void {
  if (file === undefined) {
    Reflect.deleteProperty(process.env, ENGINE_FINDINGS_FILE);
  } else {
    process.env[ENGINE_FINDINGS_FILE] = file;
  }
  replayEngineFindingsFrom(file);
}

function reportReplayFailure(error: unknown): void {
  process.stderr.write(
    `The engine replay failed, so this pass runs every rule in JavaScript: ${String(error)}\n`,
  );
}

async function replayed(worker: Worker, files: readonly string[], directory: string) {
  try {
    return await worker.replay(files, directory);
  } catch (error) {
    reportReplayFailure(error);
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
    useReplay(await replayed(worker, files, directory));
    const results = await worker.eslint.lintFiles([...files]);
    const errors = results.some((result) => result.errorCount + result.fatalErrorCount > 0);
    return { status: errors ? 1 : 0, stdout: JSON.stringify(results), stderr: '' };
  } catch (error) {
    return failure(error);
  } finally {
    useReplay(undefined);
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

function serve(worker: Worker): Promise<true> {
  return pollUntil(async () => {
    if (!serving(worker)) {
      return true;
    }
    await serveNext(worker);
    return undefined;
  });
}

if (isInvokedModule(import.meta.url)) {
  const [directory = '', configPath = '', owner = ''] = process.argv.slice(2);
  const cwd = process.cwd();
  await serve({
    directory,
    owner: Number(owner),
    eslint: new ESLint({
      cwd,
      overrideConfigFile: configPath,
      flags: nativeConfigFlags(configPath),
      warnIgnored: false,
    }),
    replay: fixReplay(cwd, process.env),
  });
}
