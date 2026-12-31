import { realpathSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { ENFORCED_MUTATION_STATUSES } from '../../../../../shared/policy.mts';
import { positiveInteger } from '../../../../../shared/rules/finding-parts.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import type {
  Mutant,
  MutantLocation,
  MutationReport,
} from '../../quality-areas/typed/mutation.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';

const ts = typescriptApi();

const SURVIVOR_STATUSES = new Set(ENFORCED_MUTATION_STATUSES);

export type SurvivorChecker = {
  readonly baselineErrorCount: number;
  readonly hasCompileError: (filePath: string, mutatedText: string) => Promise<boolean>;
  readonly close: () => Promise<void>;
};

export function isSurvivorStatus(status: string): boolean {
  return SURVIVOR_STATUSES.has(status);
}

export function hasSurvivingMutants(report: MutationReport): boolean {
  return Object.values(report.files ?? {}).some((file) =>
    (file.mutants ?? []).some((mutant) => isSurvivorStatus(mutant.status)),
  );
}

export function canonicalPath(
  filePath: string,
  casing: 'sensitive' | 'insensitive' = ts.sys.useCaseSensitiveFileNames
    ? 'sensitive'
    : 'insensitive',
): string {
  const resolved = path.resolve(filePath);
  return casing === 'sensitive' ? resolved : resolved.toLowerCase();
}

export function pathKeys(filePath: string): readonly string[] {
  const resolved = canonicalPath(filePath);
  const real = valueOr(() => canonicalPath(realpathSync(filePath)), resolved);
  return real === resolved ? [resolved] : [resolved, real];
}

function offsetAt(
  source: TypeScript.SourceFile,
  position: { readonly line?: number; readonly column?: number } | undefined,
): number | undefined {
  const lineNumber = positiveInteger(position?.line);
  const columnNumber = positiveInteger(position?.column);
  if (lineNumber === undefined || columnNumber === undefined) {
    return undefined;
  }
  const lineStarts = source.getLineStarts();
  const zeroLine = lineNumber - 1;
  const lineStart = lineStarts[zeroLine];
  if (lineStart === undefined) {
    return undefined;
  }
  const nextLineStart = lineStarts[zeroLine + 1] ?? source.text.length;
  const offset = lineStart + (columnNumber - 1);
  return offset <= nextLineStart ? offset : undefined;
}

function mutantSpan(
  source: TypeScript.SourceFile,
  location: MutantLocation | undefined,
): readonly [number, number] | undefined {
  const start = offsetAt(source, location?.start);
  const end = offsetAt(source, location?.end);
  return start === undefined || end === undefined || end < start ? undefined : [start, end];
}

export function mutatedSourceText(
  source: TypeScript.SourceFile,
  mutant: Mutant,
): string | undefined {
  if (mutant.replacement === undefined) {
    return undefined;
  }
  const span = mutantSpan(source, mutant.location);
  return span === undefined
    ? undefined
    : source.text.slice(0, span[0]) + mutant.replacement + source.text.slice(span[1]);
}
