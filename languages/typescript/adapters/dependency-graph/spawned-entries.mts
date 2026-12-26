import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { projectFilesUnder } from '../../../../shared/project-files/project-files.mts';
import { SCRIPT_FILE } from '../../../../shared/patterns/file-patterns.mts';

const SKIPPED_DIRECTORIES = new Set(['node_modules', '.git']);
const ROOT_OUTPUT_DIRECTORIES = new Set(['dist', 'coverage', path.join('reports', 'quality')]);
const DIRNAME_JOIN =
  /path\.(?:join|resolve)\(\s*(?:import\.meta\.dirname|__dirname)\s*,\s*(['"])([^'"\n]+)\1\s*\)/gu;
const URL_PATTERN = /new URL\(\s*(['"])(\.{1,2}\/[^'"\n]+)\1\s*,\s*import\.meta\.url\s*\)/gu;

function isSkipped(absolute: string, entry: { readonly name: string }, directory: string): boolean {
  return (
    SKIPPED_DIRECTORIES.has(entry.name) ||
    ROOT_OUTPUT_DIRECTORIES.has(path.relative(path.resolve(directory), path.resolve(absolute))) ||
    entry.name.startsWith('.nitpicker')
  );
}

function sourceFiles(directory: string): string[] {
  return projectFilesUnder(directory, {
    includeIgnored: true,
    skipDirectory: (absolute, entry) => isSkipped(absolute, entry, directory),
  }).filter((file) => SCRIPT_FILE.test(path.basename(file)));
}

function literalTargets(text: string): string[] {
  return [...text.matchAll(DIRNAME_JOIN), ...text.matchAll(URL_PATTERN)].map((match) =>
    String(match[2]),
  );
}

function existingTargets(file: string): string[] {
  return literalTargets(readFileSync(file, 'utf8'))
    .map((target) => path.resolve(path.dirname(file), target))
    .filter((resolved) => SCRIPT_FILE.test(resolved) && existsSync(resolved));
}

export function spawnedEntryFiles(projectRoot: string): string[] {
  const entries = new Set<string>();
  for (const file of sourceFiles(projectRoot)) {
    for (const resolved of existingTargets(file)) {
      entries.add(path.relative(projectRoot, resolved).split(path.sep).join('/'));
    }
  }
  return [...entries].sort();
}
