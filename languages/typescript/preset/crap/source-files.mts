import { readFileSync } from 'node:fs';
import path from 'node:path';
import { globMatcher as untypedGlobMatcher } from '../../../../shared/paths/glob.mts';

const DEFAULT_SOURCE = 'default';

type ExclusionReason = {
  readonly source: string;
  readonly kind: string;
  readonly rule: string;
};

type GlobRule = ExclusionReason & {
  readonly pattern: { readonly test: (file: string) => boolean };
};

type ReasonCount = ExclusionReason & { readonly count: number };

export type SourceExclusionAudit = {
  readonly candidateFiles: number;
  readonly includedFiles: number;
  readonly excludedFiles: number;
  readonly reasons: readonly ReasonCount[];
};

const globMatcher: (glob: string) => GlobRule['pattern'] = untypedGlobMatcher;

const GENERATED_FILE_GLOBS: GlobRule[] = [
  '**/*.generated.ts',
  '**/*.generated.tsx',
  '**/*.gen.ts',
  '**/*.gen.tsx',
  '**/*Generated.ts',
  '**/*Generated.tsx',
  '**/*_grpc_pb.ts',
  '**/*_pb.ts',
  '**/*.pb.ts',
  '**/*.ngfactory.ts',
  '**/*.ngsummary.ts',
  '**/*.ngtypecheck.ts',
].map((glob) => ({ source: DEFAULT_SOURCE, kind: 'path', rule: glob, pattern: globMatcher(glob) }));

const GENERATED_MARKERS = [
  '@generated',
  '@auto-generated',
  'AUTO-GENERATED',
  'This file was generated',
  'This file is generated',
  'Do not edit',
  'DO NOT EDIT',
];

const DECLARATION_SUFFIXES = ['.d.ts', '.d.mts', '.d.cts'];
const OUTPUT_SEGMENTS = new Set(['build', 'out', 'target']);
const EXCLUDED_SEGMENTS = [
  '__tests__',
  '.next',
  '.nuxt',
  '.svelte-kit',
  '.turbo',
  '.vite',
  'dist',
  'coverage',
  'node_modules',
];

function isTestFileName(file: string): boolean {
  const baseName = path.basename(file).toLowerCase();
  return baseName.includes('.test.') || baseName.includes('.spec.');
}

function isCompiledSourceRoot(directories: readonly string[]): boolean {
  return directories.some(
    (segment, index) =>
      OUTPUT_SEGMENTS.has(segment) &&
      directories[index + 1] === 'src' &&
      !directories.slice(0, index).includes('src'),
  );
}

function isAnalyzable(relative: string, extensions: readonly string[]): boolean {
  const lowered = relative.toLowerCase();
  const directories = lowered.split('/').slice(0, -1);
  return (
    extensions.some((extension) => lowered.endsWith(`.${extension}`)) &&
    !DECLARATION_SUFFIXES.some((suffix) => lowered.endsWith(suffix)) &&
    !isTestFileName(lowered) &&
    !isCompiledSourceRoot(directories) &&
    !directories.some((segment) => EXCLUDED_SEGMENTS.includes(segment))
  );
}

function userGlobRule(glob: string): GlobRule {
  const normalized = glob.replaceAll('\\', '/').replace(/^\.\//u, '');
  const pattern = globMatcher(normalized.includes('/') ? normalized : `**/${normalized}`);
  return { source: 'user', kind: 'path', rule: glob, pattern };
}

function generatedDirectoryRule(relative: string): ExclusionReason | undefined {
  for (const segment of relative.split('/').slice(0, -1)) {
    const lowered = segment.toLowerCase();
    if (lowered.includes('generated')) {
      return { source: DEFAULT_SOURCE, kind: 'path', rule: 'directory segment contains generated' };
    }
    if (lowered === 'gen') {
      return { source: DEFAULT_SOURCE, kind: 'path', rule: 'directory segment is gen' };
    }
  }
  return undefined;
}

function skipWhitespace(text: string, from: number): number {
  const whitespace = /\s*/uy;
  whitespace.lastIndex = from;
  whitespace.exec(text);
  return whitespace.lastIndex;
}

function lineCommentRunEnd(text: string, start: number): number {
  const run = /(?:[\t ]*(?:\/\/|#!)[^\n]*(?:\n|$))+/uy;
  run.lastIndex = start;
  run.exec(text);
  return run.lastIndex;
}

function commentEnd(text: string, start: number): number | undefined {
  if (text.startsWith('/*', start)) {
    const close = text.indexOf('*/', start + 2);
    return close === -1 ? text.length : close + 2;
  }
  if (text.startsWith('//', start) || text.startsWith('#!', start)) {
    return lineCommentRunEnd(text, start);
  }
  return undefined;
}

function leadingCommentHeader(text: string): string {
  const ends = [0];
  for (const from of ends) {
    const next = commentEnd(text, skipWhitespace(text, from));
    if (next !== undefined) {
      ends.push(next);
    }
  }
  return text.slice(0, ends.at(-1));
}

function exclusionReason(
  file: string,
  relative: string,
  userRules: readonly GlobRule[],
): ExclusionReason | undefined {
  const rule =
    generatedDirectoryRule(relative) ??
    [...GENERATED_FILE_GLOBS, ...userRules].find(({ pattern }) => pattern.test(relative));
  if (rule) {
    return rule;
  }
  const header = leadingCommentHeader(readFileSync(file, 'utf8'));
  const marker = GENERATED_MARKERS.find((candidate) => header.includes(candidate));
  return marker ? { source: DEFAULT_SOURCE, kind: 'generatedMarker', rule: marker } : undefined;
}

function auditOf(
  candidates: number,
  included: number,
  reasons: ReadonlyMap<string, ReasonCount>,
): SourceExclusionAudit {
  return {
    candidateFiles: candidates,
    includedFiles: included,
    excludedFiles: candidates - included,
    reasons: [...reasons.values()].sort(
      (left, right) =>
        left.source.localeCompare(right.source) ||
        left.kind.localeCompare(right.kind) ||
        left.rule.localeCompare(right.rule),
    ),
  };
}

function relativeOf(projectRoot: string, file: string): string {
  return path.relative(projectRoot, file).replaceAll('\\', '/');
}

export function selectSourceFiles(
  projectRoot: string,
  files: readonly string[],
  {
    extensions,
    excludes,
  }: { readonly extensions: readonly string[]; readonly excludes: readonly string[] },
): { readonly files: string[]; readonly audit: SourceExclusionAudit } {
  const userRules = excludes.map(userGlobRule);
  const reasons = new Map<string, ReasonCount>();
  const selected: string[] = [];
  const candidates = [...new Set(files.map((file) => path.resolve(projectRoot, file)))]
    .sort()
    .filter((file) => isAnalyzable(relativeOf(projectRoot, file), extensions));
  for (const file of candidates) {
    const reason = exclusionReason(file, relativeOf(projectRoot, file), userRules);
    if (reason === undefined) {
      selected.push(file);
      continue;
    }
    const key = JSON.stringify([reason.source, reason.kind, reason.rule]);
    reasons.set(key, {
      source: reason.source,
      kind: reason.kind,
      rule: reason.rule,
      count: (reasons.get(key)?.count ?? 0) + 1,
    });
  }
  return { files: selected, audit: auditOf(candidates.length, selected.length, reasons) };
}

export function resolveInside(projectRoot: string, relative: string): string {
  const full = path.resolve(projectRoot, relative);
  if (full !== projectRoot && !full.startsWith(projectRoot + path.sep)) {
    throw new RangeError(`${relative} is outside the project root`);
  }
  return full;
}
