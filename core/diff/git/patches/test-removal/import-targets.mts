import path from 'node:path';
import { fieldOf, fieldsOf, textOf } from '../../../../../shared/values/readers.mts';
import { parsedJsonc } from '../../../../../shared/jsonc/jsonc.mts';
import { normalizeGitPath } from '../../normalize.mts';

const STATIC_IMPORT = String.raw`(?:\bfrom|\bimport)\s*(['"])([^'"\n]+)\1`;
const IMPORT_CALLS = String.raw`(?:\bimport|\brequire|\bmock|\bimportActual|\bdoMock)`;
const CALLED_IMPORT = String.raw`${IMPORT_CALLS}\s*\(\s*(['"\x60])([^'"\x60\n]+)\3`;
const IMPORT_SPECIFIER = new RegExp(`${STATIC_IMPORT}|${CALLED_IMPORT}`, 'gu');
const RELATIVE_SPECIFIER = /^\.\.?\//u;
const UNRESOLVABLE_SPECIFIER = /^(?:[#~/]|@\/)|\$\{|(?:^|\/)(?:\.\.?|index(?:\.[^/]*)?)\/?$/u;
const SOURCE_EXTENSIONS = ['.ts', '.tsx', '.mts', '.cts', '.js', '.jsx', '.mjs', '.cjs'];
const TYPESCRIPT_TWINS: Readonly<Record<string, readonly string[]>> = {
  '.js': ['.ts', '.tsx'],
  '.jsx': ['.tsx'],
  '.mjs': ['.mts'],
  '.cjs': ['.cts'],
};
export type AliasTest = (specifier: string) => boolean;

function candidatesOf(target: string): string[] {
  const extension = path.posix.extname(target);
  if (SOURCE_EXTENSIONS.includes(extension)) {
    const stem = target.slice(0, -extension.length);
    return [target, ...(TYPESCRIPT_TWINS[extension] ?? []).map((twin) => `${stem}${twin}`)];
  }
  return [
    target,
    ...SOURCE_EXTENSIONS.map((each) => `${target}${each}`),
    ...SOURCE_EXTENSIONS.map((each) => `${target}/index${each}`),
  ];
}

export function aliasTestOf(config: string | undefined): AliasTest {
  const parsed = config === undefined ? undefined : parsedJsonc(config);
  if (parsed?.kind !== 'json') {
    return () => true;
  }
  const paths = fieldOf(fieldOf(parsed.value, 'compilerOptions'), 'paths');
  if (paths === undefined && fieldOf(parsed.value, 'extends') !== undefined) {
    return () => true;
  }
  const patterns = Object.keys(fieldsOf(paths));
  return (specifier) =>
    patterns.some((pattern) => {
      const star = pattern.indexOf('*');
      const prefix = pattern.slice(0, star);
      const suffix = pattern.slice(star + 1);
      return star === -1
        ? specifier === pattern
        : specifier.length >= prefix.length + suffix.length &&
            specifier.startsWith(prefix) &&
            specifier.endsWith(suffix);
    });
}

function insideProject(file: string, project: string): boolean {
  return project === '' ? !file.startsWith('../') : file.startsWith(`${project}/`);
}

type ImportContext = {
  readonly project: string;
  readonly files: ReadonlySet<string>;
  readonly isAlias: AliasTest | undefined;
};

function targetsForSpecifier(
  file: string,
  specifier: string,
  { project, files, isAlias }: ImportContext,
): string[] | undefined {
  if (UNRESOLVABLE_SPECIFIER.test(specifier)) {
    return undefined;
  }
  if (!RELATIVE_SPECIFIER.test(specifier)) {
    return isAlias?.(specifier) === true ? undefined : [];
  }
  const target = normalizeGitPath(path.posix.join(path.posix.dirname(file), specifier));
  if (!insideProject(target, project)) {
    return undefined;
  }
  const matches = candidatesOf(target).filter((candidate) => files.has(candidate));
  return matches.length === 0 ? undefined : matches;
}

export function importedTargets(
  file: string,
  text: string,
  context: ImportContext,
): string[] | undefined {
  const targets: string[] = [];
  for (const [, , staticSpecifier, , calledSpecifier] of text.matchAll(IMPORT_SPECIFIER)) {
    const specifier = textOf(staticSpecifier ?? calledSpecifier)
      .split('?', 1)
      .join('');
    const matches = targetsForSpecifier(file, specifier, context);
    if (matches === undefined) {
      return undefined;
    }
    for (const match of matches) {
      targets.push(match);
    }
  }
  return targets;
}
