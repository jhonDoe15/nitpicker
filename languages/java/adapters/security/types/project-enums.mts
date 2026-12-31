import { readdirSync } from 'node:fs';
import path from 'node:path';
import { isDirectory, readTextIfExists } from '../../../../../shared/filesystem.mts';
import { readOnce } from '../../../../../shared/values/caching/frozen-reads.mts';
import { blanked } from '../../reporting/source-facts/java-model.mts';

const TYPE_NAME = /(?<![\w$.@])(enum|class|record|interface)\s+([A-Z][\w$]*)/gu;

function javaFiles(directory: string): string[] {
  if (!isDirectory(directory)) {
    return [];
  }
  return readdirSync(directory, { recursive: true, encoding: 'utf8' })
    .filter((file) => file.endsWith('.java'))
    .map((file) => path.join(directory, file));
}

const enumNames = readOnce((directories: string): ReadonlySet<string> => {
  const declared = directories
    .split('\0')
    .flatMap((directory) => javaFiles(directory))
    .flatMap((file) => [...blanked(readTextIfExists(file)).matchAll(TYPE_NAME)]);
  const others = new Set(declared.filter((match) => match[1] !== 'enum').map((match) => match[2]));
  return new Set(
    declared
      .filter((match) => match[1] === 'enum')
      .map((match) => String(match[2]))
      .filter((name) => !others.has(name)),
  );
});

/** Whether a simple name is declared in the project's sources as an enum and as nothing else. */
export function projectEnums(
  projectRoot: string,
  sourceRoots: readonly string[],
): (name: string) => boolean {
  let names: ReadonlySet<string> | undefined;
  return (name) => {
    names ??= enumNames(sourceRoots.map((root) => path.resolve(projectRoot, root)).join('\0'));
    return names.has(name);
  };
}
