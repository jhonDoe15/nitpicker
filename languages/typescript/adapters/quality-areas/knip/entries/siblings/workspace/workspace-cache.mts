import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { hash } from '../../../../../../../../shared/rules/finding-parts.mts';
import { attempt, valueOr } from '../../../../../../../../shared/values/attempt/attempt.mts';
import { removeQuietly } from '../../../../../../../../shared/values/cleanup/remove-quietly.mts';
import {
  fieldOf,
  fieldsOf,
  isPlainObject,
  isText,
  parseJson,
} from '../../../../../../../../shared/values/readers.mts';

export type WorkspaceMember = {
  readonly dir: string;
  readonly name: string;
};

export type SiblingImports = {
  readonly subpaths: readonly string[];
  readonly files: readonly string[];
};

export type WorkspaceSearch = Readonly<Record<string, SiblingImports>>;

type WorkspaceCacheTarget = {
  readonly folder: string;
  readonly workspaceRoot: string;
  readonly members: readonly WorkspaceMember[];
};

const FORMAT = 1;

function stringList(value: unknown): readonly string[] | undefined {
  return Array.isArray(value) && value.every(isText) ? value : undefined;
}

function entryOf(value: unknown): SiblingImports | undefined {
  const subpaths = stringList(fieldOf(value, 'subpaths'));
  const files = stringList(fieldOf(value, 'files'));
  return subpaths === undefined || files === undefined ? undefined : { subpaths, files };
}

function parsedSearch(value: unknown): WorkspaceSearch | undefined {
  if (fieldOf(value, 'format') !== FORMAT) {
    return undefined;
  }
  const rawEntries = fieldOf(value, 'entries');
  if (!isPlainObject(rawEntries)) {
    return undefined;
  }
  const entries: Record<string, SiblingImports> = {};
  for (const [dir, raw] of Object.entries(fieldsOf(rawEntries))) {
    const entry = entryOf(raw);
    if (entry === undefined) {
      return undefined;
    }
    entries[dir] = entry;
  }
  return entries;
}

function cacheFileOf({ folder, workspaceRoot, members }: WorkspaceCacheTarget): string {
  const memberLines = members.map(({ dir, name }) => `${dir}\0${name}`);
  const digest = hash([workspaceRoot, ...memberLines].join('\n'));
  return path.join(folder, `${digest}.json`);
}

export function readWorkspaceSearch(target: WorkspaceCacheTarget): WorkspaceSearch | undefined {
  const file = cacheFileOf(target);
  return valueOr(() => parsedSearch(parseJson(readFileSync(file, 'utf8'))), undefined);
}

export function writeWorkspaceSearch(target: WorkspaceCacheTarget, search: WorkspaceSearch): void {
  const file = cacheFileOf(target);
  const part = `${file}.${String(process.pid)}.part`;
  const written = attempt(() => {
    mkdirSync(target.folder, { recursive: true });
    writeFileSync(part, JSON.stringify({ format: FORMAT, entries: search }));
    renameSync(part, file);
  });
  if (!written.ok) {
    removeQuietly(part);
  }
}
