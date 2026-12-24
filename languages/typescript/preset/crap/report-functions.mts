import path from 'node:path';
import type { FunctionMetric, ReportEntry } from './crap-types.mts';

const TYPESCRIPT_EXTENSIONS = ['ts', 'tsx', 'mts', 'cts'];

function entryOf(metric: FunctionMetric): ReportEntry {
  return {
    source: metric.relativePath,
    function: metric.displayName,
    lines: {
      start: metric.startLine,
      end: metric.endLine,
    },
    complexity: metric.complexity,
    statementCoverage: metric.statementCoverage,
    branchCoverage: metric.branchCoverage,
    effectiveCoverage: metric.coverage,
    crap: metric.crapScore,
  };
}

function byCrapDescending(left: ReportEntry, right: ReportEntry): number {
  if (left.crap === undefined) {
    return right.crap === undefined ? 0 : 1;
  }
  return right.crap === undefined ? -1 : right.crap - left.crap;
}

export function reportFunctionsOf(metrics: readonly FunctionMetric[]): ReportEntry[] {
  return metrics.map(entryOf).sort(byCrapDescending);
}

export function crapProjectRoot(configured: string | undefined, fallback: string): string {
  return path.resolve(configured === undefined || configured === '' ? fallback : configured);
}

export function analyzedExtensions(layout: {
  readonly javascript: boolean;
  readonly extensions: readonly string[];
}): readonly string[] {
  return layout.javascript ? layout.extensions : TYPESCRIPT_EXTENSIONS;
}

export function scoreLine(entry: ReportEntry): string {
  const score = entry.crap === undefined ? 'N/A' : entry.crap.toFixed(2);
  return `${score}\tCC ${String(entry.complexity)}\t${entry.source}:${String(entry.lines.start)}\t${entry.function}\n`;
}
