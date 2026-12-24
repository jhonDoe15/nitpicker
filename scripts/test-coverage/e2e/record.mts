import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import {
  type Coverage,
  mergedCoverage,
} from '../../../languages/typescript/adapters/test-runners/v8-coverage/merge-coverage.mts';
import { writeV8Coverage } from '../../../languages/typescript/adapters/test-runners/v8-coverage/v8-coverage.mts';
import { jsonFile } from '../../../shared/values/json/json-file.mts';
import { fieldsOf } from '../../../shared/values/readers.mts';
import { type ProcessCoverage, folded } from './process-coverage.mts';

export const RECORDED_FILE = 'e2e-coverage.json';

const SOURCE_FOLDERS = ['core', 'languages', 'shared', 'scripts'];
const SOURCE_FILE = /\.[cm]?[jt]s$/u;
const NOT_SOURCE = /\.test\.|\/fixtures\/|\.d\.[cm]?ts$/u;
const FOLD_INTERVAL_MS = 10_000;
const SETTLE_MS = 15_000;
const LISTING_TIMEOUT_MS = 60_000;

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
    .map((file) => path.join(root, file));
}

function coveredFiles(file: string): [string, Coverage][] {
  return Object.entries(fieldsOf(jsonFile(file))).map(([name, data]) => [name, fieldsOf(data)]);
}

async function writeRecording(taken: ProcessCoverage, output: string): Promise<void> {
  const compact = path.join(output, 'compact');
  const childFile = path.join(compact, 'converted', 'coverage.json');
  mkdirSync(compact, { recursive: true });
  writeFileSync(path.join(compact, 'merged.json'), JSON.stringify(taken));
  await writeV8Coverage({
    coverageDirectory: compact,
    sourcesDirectory: undefined,
    sourceFiles: taken.result.map(({ url }) => fileURLToPath(url)),
    outputFile: childFile,
  });
  const total = new Map(coveredFiles(childFile));
  const inProcess = path.join(output, 'coverage', 'coverage-final.json');
  for (const [file, data] of existsSync(inProcess) ? coveredFiles(inProcess) : []) {
    total.set(file, mergedCoverage(total.get(file), data));
  }
  writeFileSync(path.join(output, RECORDED_FILE), JSON.stringify(Object.fromEntries(total)));
  rmSync(compact, { recursive: true, force: true });
}

export async function recordChildCoverage(recording: Recording): Promise<number> {
  const { root, command, sources, environment, warn } = recording;
  const output = path.resolve(root, recording.output);
  const directory = path.join(output, 'raw');
  const sourceLengths = new Map(
    sources.map((file) => [pathToFileURL(file).href, readFileSync(file, 'utf8').length]),
  );
  let taken: ProcessCoverage = { result: [] };
  const fold = (settledBefore: number): void => {
    taken = folded(taken, { directory, sourceLengths, settledBefore, warn });
  };
  mkdirSync(directory, { recursive: true });
  const [executable = '', ...args] = command;
  const child = spawn(executable, args, {
    cwd: root,
    stdio: 'inherit',
    env: { ...environment, NODE_V8_COVERAGE: directory },
  });
  const settleMs = recording.settleMs ?? SETTLE_MS;
  const timer = setInterval(
    () => fold(Date.now() - settleMs),
    recording.foldIntervalMs ?? FOLD_INTERVAL_MS,
  );
  try {
    const [code] = await once(child, 'close');
    fold(Number.POSITIVE_INFINITY);
    await writeRecording(taken, output);
    return typeof code === 'number' ? code : 1;
  } finally {
    clearInterval(timer);
    rmSync(directory, { recursive: true, force: true });
  }
}
