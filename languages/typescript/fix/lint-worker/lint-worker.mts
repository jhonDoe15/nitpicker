import { existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { ESLint } from 'eslint';
import {
  ENGINE_FINDINGS_FILE,
  replayEngineFindingsFrom,
} from '../../../../shared/engine/engine-findings-file.mts';
import { isInvokedModule } from '../../adapters/typed/static-checks.mts';
import { nativeConfigFlags } from '../../adapters/lint-engine/compatibility/native-config.mts';
import { type FixReplay, fixReplay } from './fix-replay.mts';
import {
  isAlive,
  type LintReply,
  type LintRequest,
  pause,
  POLL_MS,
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
    delete process.env[ENGINE_FINDINGS_FILE];
  } else {
    process.env[ENGINE_FINDINGS_FILE] = file;
  }
  replayEngineFindingsFrom(file);
}

function replayFailed(error: unknown): undefined {
  process.stderr.write(
    `The engine replay failed, so this pass runs every rule in JavaScript: ${String(error)}\n`,
  );
  return undefined;
}

function failure(error: unknown): LintReply {
  const detail = error instanceof Error ? (error.stack ?? error.message) : String(error);
  return { status: 2, stdout: '', stderr: `Oops! Something went wrong! :(\n\n${detail}\n` };
}

async function linted(worker: Worker, { files }: LintRequest, id: string): Promise<LintReply> {
  const directory = path.join(worker.directory, `pass-${id}`);
  try {
    mkdirSync(directory);
    useReplay(await worker.replay(files, directory).catch(replayFailed));
    const results = await worker.eslint.lintFiles([...files]);
    const errors = results.some((result) => result.errorCount + result.fatalErrorCount > 0);
    return { status: errors ? 1 : 0, stdout: JSON.stringify(results), stderr: '' };
  } catch (error) {
    return failure(error);
  } finally {
    useReplay(undefined);
    rmSync(directory, { recursive: true, force: true });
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
    rmSync(file);
    return await linted(worker, request, id);
  } catch (error) {
    rmSync(file, { force: true });
    return failure(error);
  }
}

async function serve(worker: Worker): Promise<void> {
  const { directory, owner } = worker;
  while (existsSync(directory) && isAlive(owner)) {
    const id = nextRequest(directory);
    if (id === undefined) {
      await pause(POLL_MS);
      continue;
    }
    const file = requestPath(directory, id);
    const reply = await answered(worker, file, id);
    if (existsSync(directory)) {
      writeAtomically(replyPath(directory, id), reply);
    }
  }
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
