import { closeSync, mkdtempSync, openSync, readFileSync, rmSync, writeSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import { writeJsonList } from '../../report-output/json-list.mts';
import { listOf, parseJson } from '../../values/readers.mts';
import { findEngine } from '../engine-binary.mts';
import { engineEnvironment } from '../engine-environment.config.mts';
import { sharedLaunch } from '../checks-session/client.mts';
import type { EngineRun } from '../engine-run.mts';
import { noteEngineNotice } from '../notices/notice-scope.mts';

const COMMAND = 'files-with-words';
const STEP = {
  step: COMMAND,
  tool: 'nitpicker',
  label: 'JavaScript, file by file',
  unchecked: 'The search for generated files and for files a process starts',
  failed: false,
  ranInstead: true,
} as const;

type WordGroup = { readonly words: readonly string[]; readonly anyCase: boolean };
export type MayHold = (file: string) => boolean;
export type HeldWords = Readonly<Record<string, MayHold>>;
type SearchMode = 'detached' | 'blocking';

type Search = {
  readonly root: string;
  readonly files: readonly string[];
  readonly groups: Readonly<Record<string, WordGroup>>;
};

type Waiting = { readonly folder: string; readonly answer: () => unknown };

const OUT_FILE = 'holding.json';

function answerIn(folder: string, run: EngineRun): unknown {
  if (run.status !== 0) {
    noteEngineNotice({ ...STEP, reason: `the engine failed: ${run.stderr.trim()}` });
    return undefined;
  }
  return parseJson(readFileSync(path.join(folder, OUT_FILE), 'utf8'));
}

function writeRequest(file: string, { root, files, groups }: Search): void {
  const descriptor = openSync(file, 'w');
  try {
    const asked = { root: path.resolve(root), groups: Object.values(groups) };
    writeSync(descriptor, `${JSON.stringify(asked).slice(0, -1)},"files":`);
    writeJsonList(descriptor, files);
    writeSync(descriptor, '}');
  } finally {
    closeSync(descriptor);
  }
}

function launched(search: Search, mode: SearchMode): Waiting | undefined {
  const environment = engineEnvironment();
  const binary = findEngine(environment);
  if (binary === undefined) {
    return undefined;
  }
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-words-'));
  const request = path.join(folder, 'request.json');
  writeRequest(request, search);
  const ended = sharedLaunch(mode)(
    [COMMAND, '--request', request, '--out', path.join(folder, OUT_FILE)],
    { binary, environment },
  );
  return { folder, answer: () => answerIn(folder, ended()) };
}

function collected(waiting: Waiting | undefined): unknown {
  try {
    return waiting?.answer();
  } finally {
    if (waiting !== undefined) {
      rmSync(waiting.folder, { recursive: true, force: true });
    }
  }
}

/** Starts a search and returns the wait for it, so that the caller can work while the files are read. */
export function startWordSearch(search: Search, mode: SearchMode): () => HeldWords {
  const waiting = launched(search, mode);
  return () => {
    const answer = collected(waiting);
    if (answer === undefined) {
      return {};
    }
    const listed = new Set(search.files);
    return Object.fromEntries(
      Object.keys(search.groups).map((name, group): [string, MayHold] => {
        const holding = new Set(
          listOf(listOf(answer)[group]).map((at) => search.files[Number(at)]),
        );
        return [name, (file) => holding.has(file) || !listed.has(file)];
      }),
    );
  };
}
