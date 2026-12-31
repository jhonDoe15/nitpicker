import { readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../../../../shared/filesystem.mts';

const SETTINGS = ['settings.gradle', 'settings.gradle.kts'];

function ancestorsOf(directory: string): string[] {
  return ancestorDirectories(directory).slice(1);
}

function settingsOf(directory: string): { readonly found: boolean; readonly includes: boolean } {
  const texts = SETTINGS.map((name) => path.join(directory, name))
    .filter((file) => statSync(file, { throwIfNoEntry: false })?.isFile() === true)
    .map((file) => readFileSync(file, 'utf8'));
  return { found: texts.length > 0, includes: texts.some((text) => /\binclude/u.test(text)) };
}

export function isPartOfLargerBuild(projectRoot: string): boolean {
  const root = path.resolve(projectRoot);
  return (
    !settingsOf(root).found && ancestorsOf(root).some((directory) => settingsOf(directory).found)
  );
}

export function isOneProjectBuild(projectRoot: string, modules: number): boolean {
  const root = path.resolve(projectRoot);
  return (
    modules === 1 &&
    !settingsOf(root).includes &&
    !ancestorsOf(root).some((directory) => settingsOf(directory).found)
  );
}
