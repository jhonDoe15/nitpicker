import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { CODE_FILE } from '../../../../../../shared/patterns/file-patterns.mts';

const CODE = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';
const CONVENTIONAL_ENTRIES = `{index,main,root,entry}.${CODE}`;
const BUNDLER_CONFIG = /^(?:webpack|rspack|vite)(?:\.[\w-]+)*\.(?:config\.)?[cm]?[jt]s$/u;
const ENTRY_KEY = /\b(?:entry|input)\s*:\s*/gu;
const STRING = /(["'`])((?:\\.|(?!\1)[^\\\n])*)\1/gu;
const NOT_CODE = /\.(?:html?|s?css|less|json|svg|png)$/u;
const MAX_VALUE = 4000;
const PAIRS: Readonly<Record<string, string>> = { '[': ']', '{': '}', '(': ')' };

function depthChange(character: string, open: string, close: string): number {
  if (character === open) {
    return 1;
  }
  return character === close ? -1 : 0;
}

function valueAt(text: string, start: number): string {
  const open = text[start] ?? '';
  const close = PAIRS[open];
  if (close === undefined) {
    return text.slice(start, text.indexOf('\n', start) + 1 || text.length);
  }
  let depth = 0;
  const window = text.slice(start, Math.min(text.length, start + MAX_VALUE));
  for (const [offset, character] of window.split('').entries()) {
    depth += depthChange(character, open, close);
    if (depth === 0) {
      return text.slice(start, start + offset + 1);
    }
  }
  return text.slice(start, start + MAX_VALUE);
}

function entryPaths(text: string): string[] {
  return [...text.matchAll(ENTRY_KEY)].flatMap((match) =>
    [...valueAt(text, match.index + match[0].length).matchAll(STRING)]
      .map(([, , value = '']) => value)
      .filter((value) => value.includes('/') && !NOT_CODE.test(value) && !/[\s$]/u.test(value)),
  );
}

function entryGlobs(folder: string, entry: string): string[] {
  const relative = path.posix.normalize(path.posix.join(folder, entry));
  if (relative.startsWith('..') || path.posix.isAbsolute(relative)) {
    return [];
  }
  return CODE_FILE.test(relative)
    ? [relative]
    : [`${relative}.${CODE}`, `${relative}/index.${CODE}`];
}

function listConfigs(projectRoot: string): string[] {
  return existsSync(projectRoot) ? readdirSync(projectRoot) : [];
}

export function bundlerEntries(
  projectRoot: string,
  list: (folder: string) => string[] = listConfigs,
): string[] {
  const root = path.resolve(projectRoot);
  return list(projectRoot).flatMap((name) => {
    const config = path.resolve(root, name);
    if (!config.startsWith(root + path.sep) || path.dirname(config) !== root) {
      return [];
    }
    return BUNDLER_CONFIG.test(name)
      ? entryPaths(readFileSync(config, 'utf8')).flatMap((entry) => entryGlobs('.', entry))
      : [];
  });
}

export function conventionalEntries(sourceRoots: readonly string[]): string[] {
  return sourceRoots.map((root) =>
    root === '.' ? CONVENTIONAL_ENTRIES : `${root}/${CONVENTIONAL_ENTRIES}`,
  );
}
