import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { parseJson } from '../../../../shared/values/readers.mts';

const FIXTURE_FILE = 'Fixture file';

export type FileMap = Readonly<Record<string, string>>;

export function writeFiles(
  root: string,
  files: Readonly<Record<string, string | Uint8Array>>,
): void {
  for (const [relativePath, contents] of Object.entries(files)) {
    const filePath = insideFolder(root, relativePath, FIXTURE_FILE);
    mkdirSync(path.dirname(filePath), { recursive: true });
    writeFileSync(filePath, contents);
  }
}

export function renameFile(root: string, oldPath: string, newPath: string): void {
  const source = insideFolder(root, oldPath, FIXTURE_FILE);
  const destination = insideFolder(root, newPath, FIXTURE_FILE);
  mkdirSync(path.dirname(destination), { recursive: true });
  renameSync(source, destination);
}

export function readJson(root: string, relativePath: string): unknown {
  const file = insideFolder(root, relativePath, FIXTURE_FILE);
  return parseJson(readFileSync(file, 'utf8'));
}
