import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';

export const repositoryRoot = path.resolve(import.meta.dirname, '../../..');
const IGNORED_FOLDERS = new Set(['fixtures', 'test-support', '__tests__', 'e2e', '__pycache__']);
const ENGINE_FILE = /\.rs$/u;
const ENGINE_TEST = /(?:^|\/)tests(?:\.rs|\/)/u;
const SOURCE_FILE = /\.(?:[cm]?js|mts|py|java|kt|kts|gradle)$/u;
const TEST_FILE = /\.test\.(?:[cm]?js|mts)$/u;
const ENGINE_SOURCES: Readonly<Record<string, readonly string[]>> = {
  typescript: [
    'engine/src/project/coupling',
    'engine/src/project/design',
    'engine/src/project/limits',
    'engine/src/typescript/import_graph/checks',
    'engine/src/typescript/structure',
  ],
};

export function repositoryFile(relative: string): string {
  const absolute = path.resolve(repositoryRoot, relative);
  if (!absolute.startsWith(`${repositoryRoot}${path.sep}`)) {
    throw new Error(`${relative} is outside the repository`);
  }
  return absolute;
}

function isSource(name: string): boolean {
  return SOURCE_FILE.test(name) && !TEST_FILE.test(name);
}

export function filesBelow(
  directories: readonly string[],
  isWanted: (name: string) => boolean = isSource,
): string[] {
  const found: string[] = [];
  const pending = [...directories];
  for (const directory of pending) {
    for (const entry of readdirSync(repositoryFile(directory), { withFileTypes: true })) {
      const relative = `${directory}/${entry.name}`;
      if (entry.isDirectory()) {
        if (!IGNORED_FOLDERS.has(entry.name)) {
          pending.push(relative);
        }
      } else if (isWanted(entry.name)) {
        found.push(relative);
      }
    }
  }
  return found;
}

export function engineFiles(language: string): [string, string][] {
  return filesBelow(ENGINE_SOURCES[language] ?? [], (name) => ENGINE_FILE.test(name))
    .filter((file) => !ENGINE_TEST.test(file))
    .map((file) => [file, readFileSync(repositoryFile(file), 'utf8')]);
}
