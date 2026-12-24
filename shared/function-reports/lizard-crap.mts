import { DEFAULT_CRAP_SCORE_LIMIT } from '../policy.mts';
import { crapFindings } from '../rules/test-quality/crap.mts';
import {
  type OccurrenceCounter,
  declarationLine,
  hash,
  nameFreeHash,
  occurrenceCounter,
} from '../rules/finding-parts.mts';
import { createIdentityCounter, normalizeReportPath } from '../ingest/report-records.mts';
import { cachedValue } from '../values/caching/cached-value.mts';
import type {
  CrapResolution,
  CrapRow,
  CrapRowOptions,
  CrapState,
  SameSourceKey,
} from './typed/lizard-types.mts';

const FULL_COVERAGE = 100;
const CRAP_EXPONENT = 3;

export function calculateCrap(complexity: number, coveragePercent: number): number {
  const uncovered = 1 - coveragePercent / 100;
  return complexity * complexity * uncovered ** CRAP_EXPONENT + complexity;
}

export function spanCrapRow<Fn extends { file: string; name: string; start: number; end: number }>(
  fn: Fn,
  ccn: number,
): CrapRow & { readonly name: string; readonly fn: Fn } {
  return {
    ccn,
    file: fn.file,
    name: fn.name,
    longName: fn.name,
    start: fn.start,
    end: fn.end,
    numberedAmongSameSource: true,
    fn,
  };
}

export function ingestCrapRows<Row extends CrapRow>(
  parsed: readonly Row[],
  options: CrapRowOptions,
  resolve: (fn: Row, filePath: string) => CrapResolution,
): { readonly findings: ReturnType<typeof crapFindings> } {
  const tool = options.tool ?? 'crap';
  const limit = options.limit ?? DEFAULT_CRAP_SCORE_LIMIT;
  const state: CrapState<Row> = {
    options,
    limit,
    resolve,
    counters: new Map(),
    sameSourceByFile: new Map(),
  };
  const functions = parsed.flatMap((fn) => {
    const filePath = normalizeReportPath(fn.file, options.root);
    return filePath === undefined ? [] : [crapRow(fn, filePath, state)];
  });
  return {
    findings: crapFindings(functions, {
      tool,
      limit,
      ...(options.unknownMessage === undefined ? {} : { unknownMessage: options.unknownMessage }),
    }),
  };
}

function sourceHashOf(coverage: number | undefined, text: string | undefined): string | undefined {
  return coverage === undefined || text === undefined ? undefined : hash(text);
}

function textKeys(
  fn: CrapRow,
  name: string,
  text: string | undefined,
): { anchor?: string; declarationKey?: string } {
  return text === undefined || text === ''
    ? {}
    : {
        anchor: `function:crap:text:${nameFreeHash(text, name)}`,
        declarationKey: `function:${name}:declaration:${hash(fn.signature ?? declarationLine(text))}:crap`,
      };
}

type RowSource = SameSourceKey & { readonly filePath: string };

function rowKey<Row extends CrapRow>(
  fn: Row,
  { filePath, name, sourceHash, over }: RowSource,
  { counters, sameSourceByFile }: CrapState<Row>,
): string {
  return fn.numberedAmongSameSource === true
    ? keyAmongSameSource(cachedValue(sameSourceByFile, filePath, occurrenceCounter), {
        name,
        sourceHash,
        over,
      })
    : cachedValue(counters, filePath, createIdentityCounter)(`function:${name}`);
}

function crapRow<Row extends CrapRow>(fn: Row, filePath: string, state: CrapState<Row>) {
  const { options, limit, resolve } = state;
  const { coverage, name = fn.longName ?? '' } = resolve(fn, filePath);
  const crap = coverage === undefined ? undefined : calculateCrap(fn.ccn, coverage);
  const text = options.sourceText?.({ file: filePath, start: fn.start, end: fn.end });
  const sourceHash = sourceHashOf(coverage, text);
  const over = crap === undefined || crap >= limit;
  const key = rowKey(fn, { filePath, name, sourceHash, over }, state);
  return {
    path: filePath,
    name,
    identity: sourceHash === undefined ? key : `${key}:source:${sourceHash}`,
    ratchetKey: `${key}:crap`,
    ...textKeys(fn, name, text),
    line: fn.start,
    endLine: fn.end,
    crap,
    covered: coverage !== undefined && coverage >= FULL_COVERAGE,
  };
}

function keyAmongSameSource(
  nextOccurrence: OccurrenceCounter,
  { name, sourceHash, over }: SameSourceKey,
): string {
  const base = `function:${name}`;
  if (!over) {
    return base;
  }
  const occurrence = nextOccurrence(`${base}\0${String(sourceHash)}`);
  return occurrence === 1 ? base : `${base}#${String(occurrence)}`;
}
