import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { existsSync } from 'node:fs';
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import {
  type Coverage,
  mergedCoverage,
} from '../../../languages/typescript/adapters/test-runners/v8-coverage/merge-coverage.mts';
import { writeV8Coverage } from '../../../languages/typescript/adapters/test-runners/v8-coverage/v8-coverage.mts';
import { insideFolder } from '../../../shared/paths/contained-path.mts';
import { jsonFile } from '../../../shared/values/json/json-file.mts';
import { fieldsOf } from '../../../shared/values/readers.mts';
import { type ProcessCoverage, folded, ranLength, sourceUrlComment } from './process-coverage.mts';

export const RECORDED_FILE = 'e2e-coverage.json';

const SOURCE_FOLDERS = ['core', 'languages', 'shared', 'scripts'];
const SOURCE_FILE = /\.[cm]?[jt]s$/u;
const NOT_SOURCE = /\.test\.|\/fixtures\/|\.d\.[cm]?ts$/u;
const FOLD_INTERVAL_MS = 10_000;
const SETTLE_MS = 15_000;
const LISTING_TIMEOUT_MS = 60_000;
const COMMAND_TIMEOUT_MS = 7_200_000;

export type Recording = {
  readonly root: string;
  readonly output: string;
  readonly command: readonly string[];
  readonly sources: readonly string[];
  readonly environment: NodeJS.ProcessEnv;
  readonly warn: (message: string) => void;
  readonly foldIntervalMs?: number;
  readonly settleMs?: number;
};

export function trackedSources(root: string): string[] {
  return execFileSync('git', ['ls-files', '-z', ...SOURCE_FOLDERS], {
    cwd: root,
    encoding: 'utf8',
    timeout: LISTING_TIMEOUT_MS,
  })
    .split('\0')
    .filter((file) => SOURCE_FILE.test(file) && !NOT_SOURCE.test(file))
    .map((file) => insideFolder(root, file, 'The source'));
}

function coveredFiles(file: string): [string, Coverage][] {
  return existsSync(file)
    ? Object.entries(fieldsOf(jsonFile(file))).map(([name, data]) => [name, fieldsOf(data)])
    : [];
}

async function writeStrippedCopies(taken: ProcessCoverage, directory: string): Promise<void> {
  await mkdir(directory, { recursive: true });
  await Promise.all(
    taken.result.map(async (script, index) => {
      const source = await readFile(fileURLToPath(script.url), 'utf8');
      if (ranLength(script) === source.length) {
        return;
      }
      const ran = `${stripTypeScriptTypes(source, { mode: 'strip' })}${sourceUrlComment(script.url)}`;
      await writeFile(
        path.join(directory, path.basename(`${String(index)}.json`)),
        JSON.stringify({ url: script.url, source: ran }),
      );
    }),
  );
}

async function writeRecording(taken: ProcessCoverage, output: string): Promise<void> {
  const compact = path.join(output, 'compact');
  const childFile = path.join(compact, 'converted', 'coverage.json');
  const copies = path.join(compact, 'sources');
  await writeStrippedCopies(taken, copies);
  await writeFile(path.join(compact, 'merged.json'), JSON.stringify(taken));
  await writeV8Coverage({
    coverageDirectory: compact,
    sourcesDirectory: copies,
    sourceFiles: taken.result.map(({ url }) => fileURLToPath(url)),
    outputFile: childFile,
  });
  const total = new Map(coveredFiles(childFile));
  const inProcess = path.join(output, 'coverage', 'coverage-final.json');
  for (const [file, data] of coveredFiles(inProcess)) {
    total.set(file, mergedCoverage(total.get(file), data));
  }
  await writeFile(path.join(output, RECORDED_FILE), JSON.stringify(Object.fromEntries(total)));
  await rm(compact, { recursive: true, force: true });
}

async function lengthsOf(sources: readonly string[]): Promise<Map<string, number>> {
  const lengths = sources.map(async (file): Promise<[string, number]> => {
    const source = await readFile(file, 'utf8');
    return [pathToFileURL(file).href, source.length];
  });
  return new Map(await Promise.all(lengths));
}

async function exitCodeWhileFolding(
  { root, command, environment, settleMs = SETTLE_MS, foldIntervalMs }: Recording,
  directory: string,
  fold: (settledBefore: number) => void,
): Promise<number> {
  const [executable = '', ...args] = command;
  const child = spawn(executable, args, {
    cwd: root,
    stdio: 'inherit',
    env: { ...environment, NODE_V8_COVERAGE: directory },
    timeout: COMMAND_TIMEOUT_MS,
  });
  const timer = setInterval(() => {
    fold(Date.now() - settleMs);
  }, foldIntervalMs ?? FOLD_INTERVAL_MS);
  try {
    const closed: unknown[] = await once(child, 'close');
    const code = closed[0];
    return typeof code === 'number' ? code : 1;
  } finally {
    clearInterval(timer);
  }
}

export async function recordChildCoverage(recording: Recording): Promise<number> {
  const { root, sources, warn } = recording;
  const output = insideFolder(root, recording.output, 'The output folder');
  const directory = path.join(output, 'raw');
  const sourceLengths = await lengthsOf(sources);
  let taken: ProcessCoverage = { result: [] };
  function fold(settledBefore: number): void {
    taken = folded(taken, { directory, sourceLengths, settledBefore, warn });
  }
  await mkdir(directory, { recursive: true });
  try {
    const code = await exitCodeWhileFolding(recording, directory, fold);
    try {
      fold(Number.POSITIVE_INFINITY);
      await writeRecording(taken, output);
    } catch (error) {
      warn(`nothing was recorded: ${String(error)}`);
    }
    return code;
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}
