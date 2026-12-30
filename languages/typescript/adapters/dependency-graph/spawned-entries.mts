import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { startWordSearch } from '../../../../shared/engine/words/files-with-words.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import { SCRIPT_FILE } from '../../../../shared/patterns/file-patterns.mts';

const SKIPPED_DIRECTORIES = new Set(['node_modules', '.git']);
const ROOT_OUTPUT_DIRECTORIES = ['dist', 'coverage', path.join('reports', 'quality')];
const DIRNAME_JOIN =
  /path\.(?:join|resolve)\(\s*(?:import\.meta\.dirname|__dirname)\s*,\s*(['"])([^'"\n]+)\1\s*\)/gu;
const OWN_FOLDER = {
  words: ['import.meta.dirname', 'import.meta.url', '__dirname'],
  anyCase: false,
};
const URL_PATTERN = /new URL\(\s*(['"])(\.{1,2}\/[^'"\n]+)\1\s*,\s*import\.meta\.url\s*\)/gu;

function sourceFiles(directory: string): string[] {
  const outputs = new Set(ROOT_OUTPUT_DIRECTORIES.map((name) => path.resolve(directory, name)));
  return projectFilePaths(directory, {
    includeIgnored: true,
    skipDirectory: (absolute, { name }) =>
      SKIPPED_DIRECTORIES.has(name) || outputs.has(absolute) || name.startsWith('.nitpicker'),
  }).filter((file) => SCRIPT_FILE.test(path.posix.basename(file)));
}

function filesNamingTheirFolder(projectRoot: string): string[] {
  const files = sourceFiles(projectRoot);
  const search = { root: projectRoot, files, groups: { ownFolder: OWN_FOLDER } };
  const namesFolder = startWordSearch(search, 'blocking')()['ownFolder'];
  return files.filter((file) => namesFolder?.(file) ?? true);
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
  for (const file of filesNamingTheirFolder(projectRoot)) {
    for (const resolved of existingTargets(path.join(projectRoot, file))) {
      entries.add(path.relative(projectRoot, resolved).split(path.sep).join('/'));
    }
  }
  return [...entries].sort();
}
