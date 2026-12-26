import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';

export function runsOf(json: string): readonly unknown[] {
  const runs = fieldOf(parseJson(json), 'runs');
  return Array.isArray(runs) ? runs.map((run: unknown) => run) : [];
}

export function testsRanOf(json: string): unknown {
  return fieldOf(parseJson(json), 'testsRan');
}
