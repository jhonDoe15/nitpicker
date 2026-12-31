import { evaluateFileLimits } from '../../../../shared/rules/file-limits.mts';
import { isGeneratedRust, isTestLine } from './rust-sources.mts';
import type { FindingRow, RustPolicy, RustSource } from '../rust-types.mts';

const STRUCTURE_TOOL = 'structure';
const FILE_LINES = 'fileLines';
const FILE_CHECKS = ['lineLength', 'folderFiles'];

type LimitOptions = {
  readonly analyzerName: string;
  readonly thresholds: unknown;
  readonly exceptions: readonly unknown[];
};

function kindOf(source: RustSource): string {
  return source.test ? 'test' : 'source';
}

function productionText(source: RustSource): string {
  return source.text
    .split(/\r?\n/u)
    .filter((_line, index) => !isTestLine(source, index + 1))
    .join('\n');
}

function fileLineFindings(source: RustSource, options: LimitOptions): FindingRow[] {
  const checks = [FILE_LINES];
  if (source.test || source.testLines.length === 0) {
    return evaluateFileLimits([{ path: source.path, text: source.text, kind: kindOf(source) }], {
      ...options,
      checks,
    });
  }
  const production = evaluateFileLimits(
    [{ path: source.path, text: productionText(source), kind: 'source' }],
    { ...options, checks },
  );
  return production.length > 0
    ? production
    : evaluateFileLimits([{ path: source.path, text: source.text, kind: 'test' }], {
        ...options,
        checks,
      });
}

/**
 * File limits for Rust sources: production lines (outside `#[cfg(test)]` modules and `#[test]`
 * functions) against `fileLines`, a file with inline tests also against `testFileLines` in total,
 * files under tests/ and benches/ against `testFileLines`, and the shared line length and folder
 * file counts.
 */
export function rustStructureFindings(
  sources: readonly RustSource[],
  policy: RustPolicy = {},
): FindingRow[] {
  const checked = sources.filter((source) => !isGeneratedRust(source));
  const options: LimitOptions = {
    analyzerName: STRUCTURE_TOOL,
    thresholds: policy.fileLimits ?? {},
    exceptions: policy.exceptions ?? [],
  };
  return [
    ...checked.flatMap((source) => fileLineFindings(source, options)),
    ...evaluateFileLimits(
      checked.map((source) => ({ path: source.path, text: source.text, kind: kindOf(source) })),
      { ...options, checks: FILE_CHECKS },
    ),
  ];
}
