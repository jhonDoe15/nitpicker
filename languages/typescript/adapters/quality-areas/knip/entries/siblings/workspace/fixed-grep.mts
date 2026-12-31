import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { compareText } from '../../../../../../../../shared/paths/path-order.mts';
import { GIT_TIMEOUT_MS } from '../../../../../../../../shared/processes/deadlines.mts';
import type { Environment } from '../../../../../../../../shared/processes/environment.mts';
import { runTemporaryFolder } from '../../../../../../../../shared/processes/run-folder/run-folder.mts';
import { valueOr } from '../../../../../../../../shared/values/attempt/attempt.mts';
import { removeQuietly } from '../../../../../../../../shared/values/cleanup/remove-quietly.mts';
import type { WorkspaceMember } from './workspace-cache.mts';

const MAX_BUFFER = Number.POSITIVE_INFINITY;
const QUOTES = ['"', "'", '`'] as const;
const SHARED_SCOPE_MIN = 2;
const PATTERN_LENGTH = 16_000;
const PRINTABLE_ASCII = /^[\x20-\x7E]*$/u;

type FixedSearchRequest = {
  readonly workspaceRoot: string;
  readonly searchRoots: readonly string[];
  readonly terms: readonly string[];
  readonly environment: Environment | undefined;
};

export function isInside(inner: string, outer: string): boolean {
  return inner === outer || (inner.charAt(outer.length) === path.sep && inner.startsWith(outer));
}

export function topDirectories(directories: readonly string[]): string[] {
  const unique = [...new Set(directories)].toSorted(compareText);
  return unique.filter(
    (directory) => !unique.some((other) => other !== directory && isInside(directory, other)),
  );
}

function scopePrefixOf(name: string): string | undefined {
  const slash = name.indexOf('/');
  return name.startsWith('@') && slash > 1 ? name.slice(0, slash + 1) : undefined;
}

function quotedTerms(prefix: string): string[] {
  return QUOTES.map((quote) => `${quote}${prefix}`);
}

function minimalFixedTerms(terms: readonly string[]): string[] {
  const ordered = [...new Set(terms)]
    .filter((term) => term !== '' && !term.includes('\n') && !term.includes('\r'))
    .toSorted((left, right) => left.length - right.length || compareText(left, right));
  const kept: string[] = [];
  for (const term of ordered) {
    if (!kept.some((shorter) => term.includes(shorter))) {
      kept.push(term);
    }
  }
  return kept;
}

function packageNameTerms(targets: readonly WorkspaceMember[]): string[] {
  const scopeCounts = new Map<string, number>();
  for (const { name } of targets) {
    const scope = scopePrefixOf(name);
    if (scope !== undefined) {
      scopeCounts.set(scope, (scopeCounts.get(scope) ?? 0) + 1);
    }
  }
  const sharedScopes = new Set(
    [...scopeCounts].filter(([, count]) => count >= SHARED_SCOPE_MIN).map(([scope]) => scope),
  );
  return targets.flatMap(({ name }) => {
    if (name === '') {
      return [];
    }
    const scope = scopePrefixOf(name);
    if (scope !== undefined) {
      return sharedScopes.has(scope) ? [scope] : [`${name}/`];
    }
    return quotedTerms(`${name}/`);
  });
}

export function fixedTermsFor(
  targets: readonly WorkspaceMember[],
  aliasesByTarget: ReadonlyMap<string, readonly string[]>,
): string[] {
  const folders = targets.map(({ dir }) => `/${path.basename(dir)}`);
  const aliases = [...new Set([...aliasesByTarget.values()].flat())].flatMap(quotedTerms);
  return minimalFixedTerms([...packageNameTerms(targets), ...folders, ...aliases]);
}

function alternations(terms: readonly string[]): readonly string[] | undefined {
  if (!terms.every((term) => PRINTABLE_ASCII.test(term))) {
    return undefined;
  }
  const patterns: string[] = [];
  let pattern = '';
  for (const escaped of terms.map((term) => term.replaceAll(/\W/gu, String.raw`\$&`))) {
    if (pattern !== '' && pattern.length + escaped.length >= PATTERN_LENGTH) {
      patterns.push(pattern);
      pattern = '';
    }
    pattern = pattern === '' ? escaped : `${pattern}|${escaped}`;
  }
  return [...patterns, pattern];
}

function patternDirectory(
  patterns: readonly string[],
  environment: Environment | undefined,
): string | undefined {
  return valueOr(() => {
    const folder = mkdtempSync(
      path.join(runTemporaryFolder(environment), 'nitpicker-sibling-grep-'),
    );
    writeFileSync(path.join(folder, 'patterns'), `${patterns.join('\n')}\n`);
    return folder;
  }, undefined);
}

function gitGrep(
  { workspaceRoot, searchRoots, environment }: FixedSearchRequest,
  syntax: '-F' | '-P',
  patterns: readonly string[],
): readonly string[] | undefined {
  const folder = patternDirectory(patterns, environment);
  if (folder === undefined) {
    return undefined;
  }
  try {
    const patternFile = path.join(folder, 'patterns');
    const relativeRoots = searchRoots.map((directory) =>
      path.relative(workspaceRoot, directory).split(path.sep).join('/'),
    );
    const result = spawnSync(
      'git',
      [
        '--literal-pathspecs',
        'grep',
        '--no-color',
        '--no-full-name',
        '-I',
        '-z',
        syntax,
        '-f',
        patternFile,
        '--',
        ...relativeRoots,
      ],
      { cwd: workspaceRoot, encoding: 'utf8', maxBuffer: MAX_BUFFER, timeout: GIT_TIMEOUT_MS },
    );
    if (result.error !== undefined || (result.status !== 0 && result.status !== 1)) {
      return undefined;
    }
    return result.stdout === '' ? [] : result.stdout.split(/\r?\n/u);
  } finally {
    removeQuietly(folder);
  }
}

export function gitFixedSearch(request: FixedSearchRequest): readonly string[] | undefined {
  if (request.terms.length === 0 || request.searchRoots.length === 0) {
    return [];
  }
  const perl = alternations(request.terms);
  return (
    (perl === undefined ? undefined : gitGrep(request, '-P', perl)) ??
    gitGrep(request, '-F', request.terms)
  );
}
