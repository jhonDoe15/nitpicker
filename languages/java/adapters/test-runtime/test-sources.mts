import { textOf } from '../../../../shared/values/readers.mts';
import { escapeRegExp } from '../../../../shared/paths/glob.mts';

export function isAbstract(
  text: string,
  simple: string,
  { kotlinOpen }: { kotlinOpen?: true } = {},
): boolean {
  const name = escapeRegExp(simple);
  const modifiers = kotlinOpen ? 'abstract|open|sealed' : 'abstract';
  return new RegExp(
    String.raw`\b(?:(?:${modifiers})\s+(?:\w+\s+)*class|interface|@interface)\s+${name}\b`,
    'u',
  ).test(text);
}

const NAME_LITERAL = /"([\w$]+(?:\.[\w$]+)*)"/gu;

export function namesProductionCode(text: string, names: ReadonlySet<string>): boolean {
  return [...text.matchAll(NAME_LITERAL)].some((match) => names.has(textOf(match[1])));
}

const RESOURCE_LITERAL = /"(?:classpath\*?:)?([\w.\-+@/]*[\w.\-+@])"/gu;
const LEADING_SLASHES = /^\/+/u;
const LINE_COMMENT = /^\s*\/\/.*$/gmu;
const BLOCK_COMMENT = /\/\*[\s\S]*?\*\//gu;

export type ResourceRoots = {
  readonly main: readonly string[];
  readonly test: readonly string[];
  readonly isFile: (file: string) => boolean;
};

function isMainResource(relative: string, { main, test, isFile }: ResourceRoots): boolean {
  const plain = relative.includes('/') || relative.includes('.');
  if (!plain || relative.split('/').includes('..')) {
    return false;
  }
  function inside(root: string): boolean {
    return isFile(`${root.replace(/\/+$/u, '')}/${relative}`);
  }
  return main.some(inside) && !test.some(inside);
}

export function namesMainResource(text: string, roots: ResourceRoots): boolean {
  const code = text.replaceAll(BLOCK_COMMENT, '').replaceAll(LINE_COMMENT, '');
  return [...code.matchAll(RESOURCE_LITERAL)].some((match) =>
    isMainResource(textOf(match[1]).replace(LEADING_SLASHES, ''), roots),
  );
}
