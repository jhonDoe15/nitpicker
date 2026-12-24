import path from 'node:path';
import { gradleStatements, quotedGroups } from './gradle-script.mts';
import type { FileReader, GradleStatement } from '../typed/narrowing-types.mts';

type DeclaredRoots = {
  readonly set: string;
  readonly language: string;
  readonly roots: string[];
  readonly replaces: boolean;
};
type SetState = { readonly replaced: Map<string, string[]>; readonly added: string[] };

const QUOTED = /"([^"\n]*)"|'([^'\n]*)'/gu;
const SOURCE_SET_NAME =
  /sourceSets(?:\.(?:named|getByName|create|register|maybeCreate)\(\s*["'](\w+)["']\s*\)|\[\s*["'](\w+)["']\s*\]|\.(\w+))/u;
const LANGUAGE = /\b(kotlin|java|groovy|scala)\b/u;
const SRC_DIRS = /srcDirs?|setSrcDirs/u;
const REPLACES_ROOTS = /\bsrcDirs\s*=(?!=)|\bsetSrcDirs\s*\(/u;
const ADDS_ONLY = /\bsrcDirs?\s*\+=/u;
const ROOT_PREFIX = /^\$\{?(?:project\.)?(?:projectDir|rootDir)\}?\/?/u;
const ROOT_DIRECTORY = /^\$\{?rootDir\}?/u;
const DEFAULT_SETS = ['main', 'test'];
const LANGUAGES = ['java', 'kotlin'];

function inModule(module: string, value: string): string {
  return module === '.' ? value : path.posix.join(module, value);
}

function resolvedRoot(module: string, value: string): string | undefined {
  const absolute = ROOT_DIRECTORY.test(value);
  const relative = path.posix.normalize(value.replace(ROOT_PREFIX, ''));
  if (relative.includes('$') || relative.startsWith('/') || relative.startsWith('..')) {
    return undefined;
  }
  return absolute ? relative : inModule(module, relative);
}

function sourceSetOf(composed: string): string | undefined {
  const found = SOURCE_SET_NAME.exec(composed);
  return found === null ? undefined : (found[1] ?? found[2] ?? found[3]);
}

function declaredRoots(
  { path: headers, text }: GradleStatement,
  module: string,
): DeclaredRoots | undefined {
  const composed = [...headers, text].join('.');
  const bare = composed.replaceAll(QUOTED, '""');
  const language =
    LANGUAGE.exec(bare.slice(Math.max(0, bare.indexOf('sourceSets'))))?.[1] ?? 'java';
  const set = sourceSetOf(composed);
  const keyword = text.search(SRC_DIRS);
  if (
    set === undefined ||
    keyword === -1 ||
    !LANGUAGES.includes(language) ||
    /\bresources\b/u.test(bare)
  ) {
    return undefined;
  }
  return {
    set,
    language,
    roots: quotedGroups(text.slice(keyword), QUOTED)
      .map((value) => resolvedRoot(module, value))
      .filter((root) => root !== undefined),
    replaces: REPLACES_ROOTS.test(bare) && !ADDS_ONLY.test(bare),
  };
}

function defaultRoot(module: string, set: string, language: string): string {
  return inModule(module, `src/${set}/${language}`);
}

function addDeclared(declared: Map<string, SetState>, found: DeclaredRoots): void {
  const state: SetState = declared.get(found.set) ?? { replaced: new Map(), added: [] };
  if (found.replaces) {
    state.replaced.set(found.language, found.roots);
  } else {
    for (const root of found.roots) {
      state.added.push(root);
    }
  }
  declared.set(found.set, state);
}

function setRoots(module: string, statements: readonly GradleStatement[]): string[] {
  const declared = new Map<string, SetState>();
  for (const statement of statements) {
    const found = declaredRoots(statement, module);
    if (found !== undefined) {
      addDeclared(declared, found);
    }
  }
  return [...new Set([...DEFAULT_SETS, ...declared.keys()])].flatMap((set) => {
    const state: SetState = declared.get(set) ?? { replaced: new Map(), added: [] };
    const roots = LANGUAGES.flatMap(
      (language) => state.replaced.get(language) ?? [defaultRoot(module, set, language)],
    );
    return [...new Set([...roots, ...state.added])];
  });
}

export function gradleSourceRoots(files: readonly string[], readFile: FileReader): string[] {
  return files
    .filter((file) => /(?:^|\/)build\.gradle(?:\.kts)?$/u.test(file))
    .flatMap((file) => setRoots(path.posix.dirname(file), gradleStatements(readFile(file) ?? '')));
}
