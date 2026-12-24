import path from 'node:path';
import { escapeRegExp } from '../../../../../../../shared/paths/glob.mts';
import { CODE_FILE } from '../../../../../../../shared/patterns/file-patterns.mts';
import {
  pathOptionsOf,
  resolveModuleSpecifier,
} from '../../../../../preset/modules/module-resolution.mts';
import {
  scannedText,
  textOf,
} from '../../../../../preset/unused-api/workspace/import-scans/scanned-text.mts';
import {
  aliasEntries,
  baseUrlOf,
} from '../../../../../preset/unused-api/workspace/sibling-imports.mts';

const QUOTE = `["'\`]`;
const NOT_QUOTE = `[^"'\`]`;
const GLOB_CHARACTER = /[\\*?[\]{}()!+@|]/gu;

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

function enteringPrefixes(root: string, directory: string): string[] {
  const options = pathOptionsOf(directory);
  const baseUrl = baseUrlOf(options);
  const mapped = aliasEntries(directory, options).flatMap(([pattern, targets]) =>
    targets.map((target) => enteringPrefix(root, pattern, target)),
  );
  const based =
    baseUrl === undefined ? undefined : enteringPrefix(root, '*', path.join(baseUrl, '*'));
  return [...mapped, based].filter((prefix) => prefix !== undefined);
}

/** The extended regular expressions that find a line with a path or an alias from `siblings` into `root`. */
export function enteringLines(root: string, siblings: readonly string[]): string[] {
  const prefixes = new Set(siblings.flatMap((directory) => enteringPrefixes(root, directory)));
  const folder = escapeRegExp(path.basename(root));
  return [
    `${QUOTE}\\.\\.?/(${NOT_QUOTE}*/)?${folder}(/${NOT_QUOTE}*)?${QUOTE}`,
    ...[...prefixes].map((prefix) => `${QUOTE}${escapeRegExp(prefix)}${NOT_QUOTE}*${QUOTE}`),
  ];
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
  return [...new Set(entered)]
    .filter((file) => file !== undefined)
    .map((file) => file.replaceAll(GLOB_CHARACTER, String.raw`\$&`));
}
