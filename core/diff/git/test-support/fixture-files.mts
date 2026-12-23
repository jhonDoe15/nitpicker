import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { parseJson } from '../../../../shared/values/readers.mts';

export type FileMap = Readonly<Record<string, string>>;

export function writeFiles(
  root: string,
  files: Readonly<Record<string, string | Uint8Array>>,
): void {
  for (const [relativePath, contents] of Object.entries(files)) {
    const filePath = insideFolder(root, relativePath, 'Fixture file');
    mkdirSync(path.dirname(filePath), { recursive: true });
    writeFileSync(filePath, contents);
  }
}

export function renameFile(root: string, oldPath: string, newPath: string): void {
  const source = insideFolder(root, oldPath, 'Fixture file');
  const destination = insideFolder(root, newPath, 'Fixture file');
  mkdirSync(path.dirname(destination), { recursive: true });
  renameSync(source, destination);
}

export function readJson(root: string, relativePath: string): unknown {
  const file = insideFolder(root, relativePath, 'Fixture file');
  return parseJson(readFileSync(file, 'utf8'));
}
