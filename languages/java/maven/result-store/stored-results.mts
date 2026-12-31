import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import {
  createDirectoryStore,
  type CacheStore,
} from '../../../../core/diff/cache/cache-stores.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { fieldOf, fieldsOf, parseJson } from '../../../../shared/values/readers.mts';
import { storedNoticeOf } from '../../../../shared/engine/notices/engine-notices.mts';

const KEPT_DAYS = 14;
const DAY_MS = 24 * 60 * 60 * 1000;
const INCOMPLETE = /-(?:skipped|failed)\b/u;
const NOTICE = /^engine-notice-.*\.json$/u;
const ENGINE_LOG = /-engine-log\.txt$/u;
const CRASH_LOG = 'pmd-engine-log.txt';
const NOT_DONE = 'not ';
const CUSTOM_RUN = 'custom-rules-run.json';

type Output = { readonly name: string; readonly content: Buffer };

function outputsIn(folder: string): Output[] {
  return existsSync(folder)
    ? readdirSync(folder, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => path.relative(folder, path.join(entry.parentPath, entry.name)))
        .sort()
        .map((name) => ({ name, content: readFileSync(insideFolder(folder, name, 'Report')) }))
    : [];
}

function written(folder: string, outputs: readonly Output[]): void {
  for (const { name, content } of outputs) {
    const target = insideFolder(folder, name, 'Stored report');
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, content);
  }
}

function isIncomplete({ name, content }: Output): boolean {
  const file = path.basename(name);
  if (INCOMPLETE.test(name) || (file === CRASH_LOG && content.length > 0)) {
    return true;
  }
  if (ENGINE_LOG.test(file) && content.toString('utf8').startsWith(NOT_DONE)) {
    return true;
  }
  return reportsFailure(file, content);
}

function reportsFailure(file: string, content: Buffer): boolean {
  if (file === CUSTOM_RUN) {
    return fieldOf(parseJson(content.toString('utf8')), 'failure') !== undefined;
  }
  return NOTICE.test(file) && storedNoticeOf(parseJson(content.toString('utf8')))?.failed !== false;
}

function differing(stored: readonly Output[], fresh: readonly Output[]): string[] {
  const before = new Map(stored.map(({ name, content }) => [name, content]));
  const after = new Map(fresh.map(({ name, content }) => [name, content]));
  return [...new Set([...before.keys(), ...after.keys()])]
    .filter((name) => !(before.get(name)?.equals(after.get(name) ?? Buffer.alloc(0)) ?? false))
    .sort((left, right) => left.localeCompare(right));
}

export type ResultStore = {
  readonly differences: (key: string, from: string) => readonly string[];
  readonly restore: (key: string, reportDir: string) => boolean;
  readonly keep: (key: string | undefined, from: string, reportDir: string) => void;
};

function entryOutputs(store: CacheStore, key: string): Output[] | undefined {
  const text = store.get(key);
  if (text === undefined || !text.startsWith(entryStart(key)) || !text.endsWith('}}')) {
    return undefined;
  }
  return Object.entries(fieldsOf(fieldOf(parseJson(text), 'files'))).map(([name, content]) => ({
    name,
    content: Buffer.from(String(content), 'base64'),
  }));
}

function entryStart(key: string): string {
  return `{"key":${JSON.stringify(key)},"files":{`;
}

export function pruneEntries(directory: string, now: number = Date.now()): void {
  if (!existsSync(directory)) {
    return;
  }
  for (const name of readdirSync(directory)) {
    const file = path.join(directory, name);
    const found = statSync(file, { throwIfNoEntry: false });
    if (found?.isFile() === true && now - found.mtimeMs > KEPT_DAYS * DAY_MS) {
      removeQuietly(file);
    }
  }
}

export function resultStore(directory: string): ResultStore {
  const store = createDirectoryStore(directory);
  return {
    differences(key, from) {
      const stored = entryOutputs(store, key);
      return stored === undefined ? [] : differing(stored, outputsIn(from));
    },
    restore(key, reportDir) {
      const outputs = entryOutputs(store, key);
      if (outputs === undefined) {
        return false;
      }
      written(reportDir, outputs);
      const now = new Date();
      const entry = insideFolder(directory, `${key}.json`, 'Entry');
      attempt(() => {
        utimesSync(entry, now, now);
      });
      return true;
    },
    keep(key, from, reportDir) {
      const outputs = outputsIn(from);
      written(reportDir, outputs);
      if (key !== undefined && !outputs.some((output) => isIncomplete(output))) {
        const files = Object.fromEntries(
          outputs.map(({ name, content }) => [name, content.toString('base64')]),
        );
        store.put(key, JSON.stringify({ key, files }));
      }
      rmSync(from, { recursive: true, force: true });
    },
  };
}
