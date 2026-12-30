import path from 'node:path';
import type { Linter } from 'eslint';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { configMadeOf, reasonOf } from './accepted-options.mts';
import { parserProjectsOf } from './metadata-projects.mts';

export type LintedPaths = { readonly root: string; readonly files: readonly string[] };

const SEVERITIES: ReadonlySet<unknown> = new Set([0, 1, 2, 'off', 'warn', 'error']);
const META_FIELDS = new Set(['name', 'basePath']);

function hasOnlyIgnores(entry: Linter.Config): boolean {
  return (
    Object.keys(entry)
      .filter((key) => !META_FIELDS.has(key))
      .join() === 'ignores'
  );
}

function hasSeverity(setting: unknown): boolean {
  return SEVERITIES.has(Array.isArray(setting) ? setting[0] : setting);
}

function rulesWhere(
  { rules }: Linter.Config,
  isWanted: (setting: unknown) => boolean,
): Record<string, Linter.RuleEntry> {
  return Object.fromEntries(
    Object.entries(rules ?? {}).flatMap(([ruleId, setting]) =>
      setting !== undefined && isWanted(setting) ? [[ruleId, setting] as const] : [],
    ),
  );
}

function foldersOf(files: readonly string[]): string[] {
  const folders = files.flatMap((file) => {
    const names = file.split('/').slice(0, -1);
    return names.map((_, depth) => `${names.slice(0, depth + 1).join('/')}/`);
  });
  return [...new Set(folders)];
}

function isMatcher(pattern: unknown): pattern is (file: string) => unknown {
  return typeof pattern === 'function';
}

function patternData(pattern: unknown, { root, files }: LintedPaths): unknown {
  return isMatcher(pattern)
    ? { paths: files.filter((file) => Boolean(pattern(path.join(root, file)))) }
    : pattern;
}

function scopeData(entry: Linter.Config, linted: LintedPaths): object {
  const { files, ignores } = entry;
  const onlyIgnores = hasOnlyIgnores(entry);
  const asksFolders = onlyIgnores && ignores?.some(isMatcher) === true;
  const ignorable = asksFolders
    ? { ...linted, files: [...foldersOf(linted.files), ...linted.files] }
    : linted;
  return {
    onlyIgnores,
    files: files?.map((pattern) =>
      Array.isArray(pattern)
        ? pattern.map((part) => patternData(part, linted))
        : patternData(pattern, linted),
    ),
    ignores: ignores?.map((pattern) => patternData(pattern, ignorable)),
  };
}

/** What the engine reads of an entry. */
export function entryData(entry: Linter.Config, linted: LintedPaths): object {
  return {
    ...parserProjectsOf(entry),
    name: entry.name,
    scope: scopeData(entry, linted),
    rules: rulesWhere(entry, hasSeverity),
    settings: entry.settings,
    globals: fieldOf(entry.languageOptions, 'globals') ?? {},
    noInlineConfig: fieldOf(entry.linterOptions, 'noInlineConfig'),
  };
}

function withoutScopeAndOptions(entry: Linter.Config): Linter.Config {
  const { files, ignores, ...rest } = entry;
  return { ...rest, rules: rulesWhere(entry, (setting) => !hasSeverity(setting)) };
}

type Refusal = { readonly refused?: string };

async function refusal(entries: readonly Linter.Config[]): Promise<Refusal> {
  try {
    await configMadeOf(entries.map(withoutScopeAndOptions));
    return {};
  } catch (error) {
    return { refused: reasonOf(error) };
  }
}

/** Why ESLint refuses an entry, for each entry it refuses whatever else applies to a file. */
export async function refusedEntries(
  entries: readonly Linter.Config[],
): Promise<readonly (string | undefined)[]> {
  const together = await refusal(entries);
  if (together.refused === undefined) {
    return [];
  }
  const alone = await Promise.all(entries.map((entry) => refusal([entry])));
  return alone.map(({ refused }) => refused);
}
