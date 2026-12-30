import type {
  BranchMapEntry,
  CoverageReport,
  CrapEntry,
  CrapReport,
  FileCoverage,
  Point,
  Span,
} from '../typed/reporting.mts';
import {
  hash,
  declarationLine,
  lazy,
  nameFreeHash,
} from '../../../../../shared/rules/finding-parts.mts';
import { functionIdentity } from '../../exceptions/function-identity.mts';
import { objectOf } from '../../../../../shared/values/readers.mts';
import type { MutantLocation, MutationReport } from '../typed/mutation.mts';

export function reportOf(value: unknown, name: string): object {
  const report = objectOf(value);
  if (report === undefined) {
    throw new TypeError(`The ${name} report is not an object`);
  }
  return report;
}
import { readFileSync, lstatSync } from 'node:fs';
import { pathInside } from '../../../../../shared/filesystem.mts';

const DEFAULT_CASE = 'the default case';
const LINE_BREAK = /\r?\n/u;
const DEFAULT_CLAUSE = /^default\b/u;
const NEVER_ANNOTATION = /^default\s*:[\s\S]*?:\s*never\b/u;
const PAIRED_ARMS = new Map<string, readonly [string, string]>([
  ['if', ['the true arm of the if', 'the false arm of the if (or its else)']],
  ['cond-expr', ['the true arm of the ?:', 'the false arm of the ?:']],
]);
const UNION_DEFAULT_HINT =
  ' (a switch that lists every member of a union needs no default: switch-exhaustiveness-check proves it complete)';
const VALUE_DEFAULT_HINT = ' (pass a value that no case lists)';

type HashedSource = ReturnType<typeof hashedSource>;

function hashedSource(projectRoot: string, file: string) {
  const source = readProjectSource(projectRoot, file);
  return {
    lines: source.split(LINE_BREAK),
    identity: lazy(() => functionIdentity(source, file)),
  };
}

export function withFunctionSourceHashes(
  parsed: unknown,
  projectRoot: string,
  needsHash: (entry: CrapEntry) => boolean = () => true,
): CrapReport {
  const report: CrapReport = reportOf(parsed, 'function');
  const sources = new Map<string, HashedSource>();
  return {
    ...report,
    functions: (report.functions ?? []).map((entry): CrapEntry => {
      if (!needsHash(entry)) {
        return entry;
      }
      const source = sources.get(entry.source) ?? hashedSource(projectRoot, entry.source);
      sources.set(entry.source, source);
      const measured =
        entry.lines?.start === undefined ? undefined : source.identity().crapFunctionName(entry);
      const name = measured ?? entry.function;
      const text = lineRange(
        source.lines,
        entry.start ?? entry.lines?.start,
        entry.end ?? entry.lines?.end,
      );
      return {
        ...entry,
        function: name,
        sourceHash: hash(text),
        ...(text === ''
          ? {}
          : { anchorHash: nameFreeHash(text, name), declarationHash: hash(declarationLine(text)) }),
      };
    }),
  };
}

export function withBranchSourceHashes(
  report: CoverageReport,
  projectRoot: string,
): CoverageReport {
  return Object.fromEntries(
    Object.entries(report).map(([absolutePath, coverage]): [string, FileCoverage] => {
      const source = readProjectSource(projectRoot, absolutePath);
      const branchSourceHashes = Object.fromEntries(
        Object.entries(coverage.branchMap ?? {}).map(([branchId, branch]) => [
          branchId,
          hash(
            JSON.stringify({
              type: branch.type,
              source: sourceLocation(source, branch.loc),
              outcomes: (branch.locations ?? []).map((location) =>
                sourceLocation(source, location),
              ),
            }),
          ),
        ]),
      );
      const uncoveredArms = Object.fromEntries(
        Object.entries(coverage.branchMap ?? {}).map(([branchId, branch]) => [
          branchId,
          describeUncoveredArms(branch, coverage.b?.[branchId], source),
        ]),
      );
      const branchFunctions = functionIdentity(source, absolutePath).branchFunctionNames(
        coverage.branchMap,
      );
      return [absolutePath, { ...coverage, branchSourceHashes, uncoveredArms, branchFunctions }];
    }),
  );
}

export function describeUncoveredArms(
  branch: BranchMapEntry,
  hits: readonly number[] | undefined,
  source: string,
): string[] {
  const locations = branch.locations ?? [];
  return (hits ?? []).flatMap((count, index) => {
    if (count > 0) {
      return [];
    }
    const name = armName(branch, index, source);
    const hint = name === DEFAULT_CASE ? defaultHint(branch, locations[index], source) : '';
    return [`${name} at ${armPosition(locations[index], branch)}${hint}`];
  });
}

function defaultHint(branch: BranchMapEntry, location: Span | undefined, source: string): string {
  const end = location?.end ?? branch.loc?.end;
  if (location?.start === undefined || end === undefined) {
    return VALUE_DEFAULT_HINT;
  }
  const clause = source.slice(offsetOf(source, location.start), offsetOf(source, end));
  return NEVER_ANNOTATION.test(clause) ? UNION_DEFAULT_HINT : VALUE_DEFAULT_HINT;
}

function armPosition(location: Span | undefined, branch: BranchMapEntry): string {
  return pointText(Number.isInteger(location?.start?.line) ? location?.start : branch.loc?.start);
}

function pointText(point: Point | undefined): string {
  return `${String(point?.line ?? '?')}:${String((point?.column ?? 0) + 1)}`;
}

function armName(branch: BranchMapEntry, index: number, source: string): string {
  const type = branch.type ?? '';
  const pair = PAIRED_ARMS.get(type);
  if (pair !== undefined) {
    return index === 0 ? pair[0] : pair[1];
  }
  switch (type) {
    case 'binary-expr':
      return `the ${sideName(index)} side of ${logicalOperator(branch, source)}`;
    case 'switch':
      return switchArmName(source, branch.locations?.[index]);
    case 'default-arg':
      return 'the default value';
    default:
      return 'a branch arm';
  }
}

function sideName(index: number): string {
  return index === 0 ? 'left' : 'right';
}

function switchArmName(source: string, location: Span | undefined): string {
  return startsWith(source, location, DEFAULT_CLAUSE) ? DEFAULT_CASE : 'a switch case';
}

function logicalOperator(branch: BranchMapEntry, source: string): string {
  const [first, second] = branch.locations ?? [];
  if (first?.start === undefined || second?.start === undefined) {
    return 'the logical expression';
  }
  const between = source.slice(offsetOf(source, first.start), offsetOf(source, second.start));
  return /\?\?|&&|\|\|/u.exec(between)?.[0] ?? 'the logical expression';
}

function startsWith(source: string, location: Span | undefined, pattern: RegExp): boolean {
  return (
    location?.start !== undefined && pattern.test(source.slice(offsetOf(source, location.start)))
  );
}

function offsetOf(source: string, { line = 1, column }: Point): number {
  const precedingLines = source.split('\n').slice(0, line - 1);
  return precedingLines.reduce((total, text) => total + text.length + 1, 0) + (column ?? 0);
}

export function withMutationSourceHashes(
  report: MutationReport,
  projectRoot: string,
): MutationReport {
  return {
    ...report,
    files: Object.fromEntries(
      Object.entries(report.files ?? {}).map(([filePath, file]) => {
        const source = readProjectSource(projectRoot, filePath);
        const identity = functionIdentity(source, filePath);
        return [
          filePath,
          {
            ...file,
            mutants: (file.mutants ?? []).map((mutant) => ({
              ...mutant,
              sourceHash: hash(sourceLocation(source, mutant.location)),
              original: sourceSnippet(source, mutant.location),
              functionName: identity.functionNameAtLine(mutant.location?.start?.line),
            })),
          },
        ];
      }),
    ),
  };
}

export function readProjectSource(projectRoot: string, relativePath: string): string {
  return readFileSync(projectFile(projectRoot, relativePath), 'utf8');
}

function projectFile(projectRoot: string, filePath: string): string {
  const absolutePath = pathInside(projectRoot, filePath);
  if (absolutePath === undefined || !lstatSync(absolutePath).isFile()) {
    throw new Error(`Analyzer source path must stay within the project: ${filePath}`);
  }
  return absolutePath;
}

function sourceLocation(source: string, location: Span | undefined): string {
  return sourceLineRange(source, location?.start?.line, location?.end?.line);
}

export function sourceSnippet(
  source: string,
  location: MutantLocation | undefined,
): string | undefined {
  const start = location?.start;
  const end = location?.end;
  if (!(hasWholeLine(start) && hasWholeLine(end))) {
    return undefined;
  }
  const lines = source.split(/\r?\n/);
  const startColumn = Number(start.column);
  const endColumn = Number(end.column);
  const first = lines[start.line - 1];
  const last = lines[end.line - 1];
  if (first === undefined || last === undefined) {
    return undefined;
  }
  return start.line === end.line
    ? first.slice(startColumn - 1, endColumn - 1)
    : [
        first.slice(startColumn - 1),
        ...lines.slice(start.line, end.line - 1),
        last.slice(0, endColumn - 1),
      ].join('\n');
}

function hasWholeLine(point: Point | undefined): point is Point & { readonly line: number } {
  return Number.isInteger(point?.line);
}

function sourceLineRange(
  source: string,
  startLine: number | undefined,
  endLine: number | undefined,
): string {
  return lineRange(source.split(LINE_BREAK), startLine, endLine);
}

function lineRange(
  lines: readonly string[],
  startLine: number | undefined,
  endLine: number | undefined,
): string {
  if (
    startLine === undefined ||
    endLine === undefined ||
    !Number.isInteger(startLine) ||
    !Number.isInteger(endLine) ||
    endLine < startLine
  ) {
    return '';
  }
  return lines.slice(startLine - 1, endLine).join('\n');
}
