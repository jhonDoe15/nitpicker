import path from 'node:path';
import type TypeScript from 'typescript';
import { CODE_FILE } from '../../../../../../../shared/patterns/file-patterns.mts';
import {
  pathOptionsOf,
  resolveModuleSpecifier,
} from '../../../../../preset/modules/module-resolution.mts';
import {
  scannedText,
  textOf,
} from '../../../../../preset/unused-api/workspace/import-scans/scanned-text.mts';
import { globOfPath } from './glob-of-path.mts';

type PathMappings = {
  readonly aliases: readonly (readonly [string, readonly string[]])[];
  readonly baseUrl: string | undefined;
};

function enteringPrefix(root: string, pattern: string, target: string): string | undefined {
  const inside = `${root}${path.sep}`;
  const [name = ''] = pattern.split('*');
  const [folder = ''] = target.split('*');
  if (target === root || folder.startsWith(inside)) {
    return name;
  }
  return target.includes('*') && root.startsWith(folder)
    ? `${name}${root.slice(folder.length).split(path.sep).join('/')}`
    : undefined;
}

function stringOption(options: TypeScript.CompilerOptions, name: string): string | undefined {
  const value: unknown = Reflect.get(options, name);
  return typeof value === 'string' ? value : undefined;
}

function aliasEntries(
  directory: string,
  options: TypeScript.CompilerOptions,
): [string, string[]][] {
  const base = stringOption(options, 'pathsBasePath') ?? directory;
  return Object.entries(options.paths ?? {}).map(([pattern, targets]) => [
    pattern,
    targets.map((target) => path.resolve(base, target)),
  ]);
}

export function pathMappingsOf(directory: string): PathMappings {
  const options = pathOptionsOf(directory);
  return { aliases: aliasEntries(directory, options), baseUrl: stringOption(options, 'baseUrl') };
}

export function enteringPrefixesWith(root: string, { aliases, baseUrl }: PathMappings): string[] {
  const mapped = aliases.flatMap(([pattern, targets]) =>
    targets.map((target) => enteringPrefix(root, pattern, target)),
  );
  const based =
    baseUrl === undefined ? undefined : enteringPrefix(root, '*', path.join(baseUrl, '*'));
  return [...mapped, based].filter((prefix) => prefix !== undefined);
}

function enteringPrefixes(root: string, directory: string): string[] {
  return enteringPrefixesWith(root, pathMappingsOf(directory));
}

function fileEntered(root: string, file: string, specifier: string): string | undefined {
  const target = resolveModuleSpecifier(specifier, file).path;
  const relative = target === undefined ? '..' : path.relative(root, target);
  return relative.startsWith('..') || path.isAbsolute(relative) || !CODE_FILE.test(relative)
    ? undefined
    : relative.split(path.sep).join('/');
}

/** The files of `root`, as knip entry patterns, that `files` of other packages import by a path or an alias. */
export function enteredFiles(root: string, files: readonly string[]): string[] {
  const entered = files.flatMap((file) => {
    const prefixes = enteringPrefixes(root, path.dirname(file));
    return scannedText(textOf(file) ?? '')
      .imports.filter(
        (specifier) =>
          specifier.startsWith('.') || prefixes.some((prefix) => specifier.startsWith(prefix)),
      )
      .map((specifier) => fileEntered(root, file, specifier));
  });
  return [...new Set(entered)].filter((file) => file !== undefined).map((file) => globOfPath(file));
}
