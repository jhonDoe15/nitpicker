import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { parseJson, textsOf } from '../../../../../shared/values/readers.mts';
import type { CargoWorkspace } from '../../rust-types.mts';

const BUILD_FOLDER = 'llvm-cov-target';
const TEST_FILES = 'tmp';
const MEMBERS_FILE = 'workspace-members.json';

export function forgetLastBuild(targetDirectory: string, { packages }: CargoWorkspace): void {
  const membersFile = path.join(targetDirectory, MEMBERS_FILE);
  const members = packages.map(({ name }) => name);
  const last = valueOr(() => textsOf(parseJson(readFileSync(membersFile, 'utf8'))), []);
  const build = path.join(targetDirectory, BUILD_FOLDER);
  const leftOver = last.every((name) => members.includes(name))
    ? path.join(build, TEST_FILES)
    : build;
  rmSync(leftOver, { recursive: true, force: true });
  writeFileSync(membersFile, JSON.stringify(members));
}
