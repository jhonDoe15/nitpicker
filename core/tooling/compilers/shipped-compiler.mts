import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';

const parseFolders: (text: string) => Readonly<Record<string, string | undefined>> = JSON.parse;

export function shippedCompilerManifest(name: string, packageRoot: string): string | undefined {
  const folders = parseFolders(
    readFileSync(path.join(import.meta.dirname, 'compiler-folders.json'), 'utf8'),
  );
  const folder = folders[name];
  if (folder === undefined) {
    return undefined;
  }
  const manifest = path.join(packageRoot, folder, 'package.json');
  return existsSync(manifest) ? manifest : undefined;
}
