import path from 'node:path';
import { fieldOf, fieldsOf, textOf } from '../../../../shared/values/readers.mts';
import { parsedJsonc } from '../../../../shared/jsonc/jsonc.mts';
import { normalizeGitPath } from '../normalize.mts';

const IMPORT_SPECIFIER =
  /(?:\bfrom|\bimport|\brequire|\bmock|\bimportActual|\bdoMock)\s*(?:\(\s*)?(['"`])([^'"`\n]+)\1/gu;
const RELATIVE_SPECIFIER = /^\.\.?\//u;
const UNRESOLVABLE_SPECIFIER = /^(?:[#~/]|@\/)|\$\{|(?:^|\/)(?:\.\.?|index(?:\.[^/]*)?)\/?$/u;
const TEST_DATA =
  /\.(?:json|jsonc|json5|snap|txt|md|ya?ml|csv|tsv|xml|html|svg|png|jpe?g|gif|sql)$/iu;
const SOURCE_EXTENSIONS = ['.ts', '.tsx', '.mts', '.cts', '.js', '.jsx', '.mjs', '.cjs'];
const TYPESCRIPT_TWINS: Readonly<Record<string, readonly string[]>> = {
  '.js': ['.ts', '.tsx'],
  '.jsx': ['.tsx'],
  '.mjs': ['.mts'],
  '.cjs': ['.cts'],
};
const MAX_FILES = 512;
const MAX_DEPTH = 32;

type BaseTree = {
  readonly project: string;
  readonly files: ReadonlySet<string>;
  readonly read: (files: readonly string[]) => ReadonlyMap<string, string>;
};
type AliasTest = (specifier: string) => boolean;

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

function aliasTestOf(config: string | undefined): AliasTest {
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

function configFor(file: string, files: ReadonlySet<string>): string | undefined {
  for (let directory = path.posix.dirname(file); ; directory = path.posix.dirname(directory)) {
    const config = ['tsconfig.json', 'jsconfig.json']
      .map((name) => path.posix.join(directory, name))
      .find((candidate) => files.has(candidate));
    if (config !== undefined || directory === '.') {
      return config;
    }
  }
}

function insideProject(file: string, project: string): boolean {
  return project === '' ? !file.startsWith('../') : file.startsWith(`${project}/`);
}

function importedTargets(
  file: string,
  text: string,
  tree: Pick<BaseTree, 'files' | 'project'>,
  isAlias: AliasTest = () => false,
): string[] | undefined {
  const targets = new Set<string>();
  for (const [, , captured] of text.matchAll(IMPORT_SPECIFIER)) {
    const specifier = textOf(captured).split('?', 1).join('');
    if (UNRESOLVABLE_SPECIFIER.test(specifier)) return undefined;
    if (!RELATIVE_SPECIFIER.test(specifier)) {
      if (isAlias(specifier)) return undefined;
      continue;
    }
    const target = normalizeGitPath(path.posix.join(path.posix.dirname(file), specifier));
    if (!insideProject(target, tree.project)) return undefined;
    const matches = candidatesOf(target).filter((candidate) => tree.files.has(candidate));
    if (matches.length === 0) return undefined;
    for (const match of matches) targets.add(match);
  }
  return [...targets];
}

export function removedTestTargetsOf(
  testFiles: readonly string[],
  tree: BaseTree,
): ReadonlySet<string> | undefined {
  const tests = new Set(testFiles.filter((file) => !TEST_DATA.test(file)));
  const targets = new Set<string>();
  const visited = new Set(tests);
  let pending = [...tests];
  const configs = new Map<string, AliasTest>();
  for (let depth = 0; pending.length > 0; depth += 1) {
    if (depth >= MAX_DEPTH || visited.size > MAX_FILES) return undefined;
    const active = pending.map((file) => ({ file, config: configFor(file, tree.files) }));
    const unread = new Set(
      active.flatMap(({ config }) => (config === undefined || configs.has(config) ? [] : [config])),
    );
    const texts = tree.read([...pending, ...unread]);
    for (const config of unread) configs.set(config, aliasTestOf(texts.get(config)));
    pending = [];
    for (const { file, config } of active) {
      const text = texts.get(file);
      const imports =
        text === undefined
          ? undefined
          : importedTargets(
              file,
              text,
              tree,
              config === undefined ? undefined : configs.get(config),
            );
      if (imports === undefined || (tests.has(file) && imports.length === 0)) return undefined;
      for (const target of imports) {
        targets.add(target.slice(tree.project === '' ? 0 : tree.project.length + 1));
        if (!visited.has(target) && !TEST_DATA.test(target)) {
          visited.add(target);
          pending.push(target);
        }
      }
    }
  }
  return targets;
}
