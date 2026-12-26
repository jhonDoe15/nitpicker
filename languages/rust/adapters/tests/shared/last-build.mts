import { chmodSync, existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { parseJson, textsOf } from '../../../../../shared/values/readers.mts';
import type { CargoWorkspace } from '../../rust-types.mts';

const BUILD_FOLDER = 'llvm-cov-target';
const TEST_FILES = 'tmp';
const OWNER_ONLY = 0o700;
const MEMBERS_FILE = 'workspace-members.json';

function foldersIn(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map(({ name }) => path.join(folder, name));
}

function unlock(folder: string): void {
  const pending = [folder];
  for (const locked of pending) {
    chmodSync(locked, OWNER_ONLY);
    for (const inside of foldersIn(locked)) {
      pending.push(inside);
    }
  }
}

function removeTestFiles(build: string): void {
  const written = [build, ...foldersIn(build)]
    .map((folder) => path.join(folder, TEST_FILES))
    .filter((folder) => existsSync(folder));
  for (const folder of written) {
    unlock(folder);
    rmSync(folder, { recursive: true, force: true });
  }
}

export function forgetLastBuild(targetDirectory: string, { packages }: CargoWorkspace): void {
  const membersFile = path.join(targetDirectory, MEMBERS_FILE);
  const members = packages.map(({ name }) => name);
  const last = valueOr(() => textsOf(parseJson(readFileSync(membersFile, 'utf8'))), []);
  const build = path.join(targetDirectory, BUILD_FOLDER);
  if (existsSync(build)) {
    removeTestFiles(build);
  }
  if (last.length === 0 || last.some((name) => !members.includes(name))) {
    rmSync(build, { recursive: true, force: true });
  }
  writeFileSync(membersFile, JSON.stringify(members));
}
