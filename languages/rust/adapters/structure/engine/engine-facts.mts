import { readFileSync } from 'node:fs';
import path from 'node:path';
import {
  engineStepOutput,
  isListable,
  type ListedFile,
} from '../../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import { isUnanswered } from '../../../../../shared/engine/notices/notice-scope.mts';
import {
  fieldOf,
  listOf,
  numberOr,
  parseJson,
  textOf,
} from '../../../../../shared/values/readers.mts';
import type { FactUnit } from '../../../../../shared/rules/facts/typed/fact-types.mts';
import type { RustContext, RustSource } from '../../rust-types.mts';
import { isTestLine } from '../rust-sources.mts';

const STEP = {
  step: 'rust-structure',
  tool: 'structure',
  label: 'the Rust structure analyzer',
  unchecked: 'The function limits and the near-duplicate check of the Rust sources',
};

export type RustFunction = {
  readonly file: string;
  readonly name: string;
  readonly start: number;
  readonly end: number;
  readonly lines: number;
  readonly parameters: number;
  readonly statements: number;
  readonly maxControlNesting: number;
  readonly complexity: number;
  readonly test: boolean;
};

function listedFiles(context: RustContext, sources: readonly RustSource[]): ListedFile[] {
  return sources
    .filter((source) => !source.test)
    .map((source) => ({ path: path.join(context.projectRoot, source.path), display: source.path }))
    .filter((file) => isListable(file) && !file.display.includes('\\'));
}

function functionOf(entry: unknown): RustFunction {
  return {
    file: textOf(fieldOf(entry, 'source')),
    name: textOf(fieldOf(entry, 'function')),
    start: numberOr(fieldOf(entry, 'start'), 0),
    end: numberOr(fieldOf(entry, 'end'), 0),
    lines: numberOr(fieldOf(entry, 'lines'), 0),
    parameters: numberOr(fieldOf(entry, 'parameters'), 0),
    statements: numberOr(fieldOf(entry, 'statements'), 0),
    maxControlNesting: numberOr(fieldOf(entry, 'maxControlNesting'), 0),
    complexity: numberOr(fieldOf(entry, 'cyclomatic'), 0),
    test: fieldOf(entry, 'test') === true,
  };
}

/**
 * The functions of the production sources as the engine's `rust-structure` command measures
 * them, test functions included (`test`). Undefined when the engine did not answer; a notice then
 * says which check did not run.
 */
export function engineFunctions(
  context: RustContext,
  sources: readonly RustSource[],
): RustFunction[] | undefined {
  const files = listedFiles(context, sources);
  const answered = engineStepOutput(
    'rust-structure',
    { files, environment: context.environment, step: STEP },
    (out) => listOf(fieldOf(parseJson(readFileSync(out, 'utf8')), 'functions')),
  );
  if (answered === undefined || isUnanswered(answered)) {
    return undefined;
  }
  return answered.map(functionOf);
}

function inTestFunction(functions: readonly RustFunction[], { start, end }: FactUnit): boolean {
  return functions.some((found) => found.start <= start && end <= found.end);
}

export type ReuseLine = {
  readonly path?: string;
  readonly nearDuplicateUnits?: readonly FactUnit[];
};

const parseLine: (text: string) => ReuseLine = JSON.parse;

export function unitsOutsideTests(
  rows: readonly ReuseLine[],
  sources: readonly RustSource[],
  functions: readonly RustFunction[],
): FactUnit[] {
  const bySource = new Map(sources.map((source) => [source.path, source]));
  const testsByFile = Map.groupBy(
    functions.filter((found) => found.test),
    (found) => found.file,
  );
  return rows.flatMap(({ path: file = '', nearDuplicateUnits = [] }) => {
    const source = bySource.get(file);
    const testFunctions = testsByFile.get(file) ?? [];
    return source === undefined
      ? []
      : nearDuplicateUnits.filter(
          (unit) => !(isTestLine(source, unit.start) || inTestFunction(testFunctions, unit)),
        );
  });
}

/**
 * The near-duplicate units of the production functions, from the engine's `rust-reuse` command:
 * units inside test code, by the engine's test flag of the functions, are left out.
 */
export function engineUnits(
  context: RustContext,
  sources: readonly RustSource[],
  functions: readonly RustFunction[],
): FactUnit[] | undefined {
  const files = listedFiles(context, sources);
  const answered = engineStepOutput(
    'rust-reuse',
    { files, environment: context.environment, step: STEP },
    (out) => [...readEngineLinesSync(out, parseLine)],
  );
  if (answered === undefined || isUnanswered(answered)) {
    return undefined;
  }
  return unitsOutsideTests(answered, sources, functions);
}
