import assert from 'node:assert/strict';
import { existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { jsonFile } from '../../../shared/values/json/json-file.mts';
import { fieldOf, listOf } from '../../../shared/values/readers.mts';

export type Script = {
  readonly url: string;
  readonly functions: readonly { readonly ranges: readonly { readonly endOffset: number }[] }[];
};

export type ProcessCoverage = { readonly result: readonly Script[] };

export type Fold = {
  readonly directory: string;
  readonly sourceLengths: ReadonlyMap<string, number>;
  readonly settledBefore: number;
  readonly warn: (message: string) => void;
};

type Merge = (coverages: readonly ProcessCoverage[]) => ProcessCoverage;

const require = createRequire(import.meta.url);
const library: unknown = require('@bcoe/v8-coverage');

function isMerge(value: unknown): value is Merge {
  return typeof value === 'function';
}

function isScript(value: unknown): value is Script {
  return typeof fieldOf(value, 'url') === 'string' && Array.isArray(fieldOf(value, 'functions'));
}

function merged(coverages: readonly ProcessCoverage[]): ProcessCoverage {
  const merge = fieldOf(library, 'mergeProcessCovs');
  assert.ok(isMerge(merge), '@bcoe/v8-coverage has no mergeProcessCovs');
  return merge(coverages);
}

export function sourceUrlComment(url: string): string {
  return `\n\n//# sourceURL=${url}`;
}

export function ranLength({ functions }: Script): number | undefined {
  return functions[0]?.ranges[0]?.endOffset;
}

export function sourceScripts(
  taken: unknown,
  sourceLengths: ReadonlyMap<string, number>,
): Script[] {
  return listOf(fieldOf(taken, 'result'))
    .filter((script) => isScript(script))
    .filter((script) => {
      const length = sourceLengths.get(script.url);
      const ran = ranLength(script);
      return (
        length !== undefined &&
        (ran === length || ran === length + sourceUrlComment(script.url).length)
      );
    });
}

export function folded(known: ProcessCoverage, fold: Fold): ProcessCoverage {
  const { directory, sourceLengths, settledBefore, warn } = fold;
  let total = known;
  for (const name of existsSync(directory) ? readdirSync(directory) : []) {
    const file = path.join(directory, path.basename(name));
    if (statSync(file).mtimeMs > settledBefore) {
      continue;
    }
    try {
      total = merged([total, { result: sourceScripts(jsonFile(file), sourceLengths) }]);
    } catch (error) {
      warn(`skipped the coverage in ${name}: ${String(error)}`);
    }
    rmSync(file, { force: true });
  }
  return total;
}
