import type {
  AnalysisClass,
  AnalysisFunction,
  Distribution,
  Metric,
  ProductionAnalysis,
  Ranked,
  UnparsedSource,
} from '../typed/analysis-types.mts';
import { largest } from '../../../../../shared/lists/lists.mts';

const LINES = 'lines';
const MEDIAN = 0.5;
const NINETIETH = 0.9;
const NINETY_FIFTH = 0.95;
const RANKING_SIZE = 20;

function percentile(values: readonly number[], fraction: number): number | undefined {
  if (values.length === 0) {
    return undefined;
  }
  const sorted = [...values].sort((left, right) => left - right);
  return sorted[Math.ceil(fraction * sorted.length) - 1];
}

type Measures<Name extends Metric> = Readonly<Record<Name, number>>;

function distribution<Name extends Metric>(
  entries: readonly Measures<Name>[],
  property: Name,
): Distribution {
  const values = entries.map((entry) => entry[property]);
  return {
    p50: percentile(values, MEDIAN),
    p90: percentile(values, NINETIETH),
    p95: percentile(values, NINETY_FIFTH),
    max: values.length === 0 ? undefined : largest(values),
  };
}

function nameOf(entry: Ranked): string {
  return entry.function ?? entry.class ?? '';
}

function rank<Name extends Metric, Entry extends Measures<Name> & Ranked>(
  entries: readonly Entry[],
  property: Name,
): Entry[] {
  return [...entries]
    .sort(
      (left, right) =>
        right[property] - left[property] ||
        left.source.localeCompare(right.source) ||
        nameOf(left).localeCompare(nameOf(right)),
    )
    .slice(0, RANKING_SIZE);
}

export type Collected = {
  readonly files: number;
  readonly lines: number;
  readonly functions: AnalysisFunction[];
  readonly classes: AnalysisClass[];
  readonly unparsed: UnparsedSource[];
};

export function productionAnalysis({
  files,
  lines,
  functions,
  classes,
  unparsed,
}: Collected): ProductionAnalysis {
  return {
    summary: { files, lines, functions: functions.length, classes: classes.length },
    distributions: {
      functionLines: distribution(functions, LINES),
      functionStatements: distribution(functions, 'statements'),
      functionControlNesting: distribution(functions, 'maxControlNesting'),
      functionParameters: distribution(functions, 'parameters'),
      classLines: distribution(classes, LINES),
      classMembers: distribution(classes, 'members'),
    },
    rankings: {
      functionLines: rank(functions, LINES),
      functionStatements: rank(functions, 'statements'),
      functionControlNesting: rank(functions, 'maxControlNesting'),
      functionParameters: rank(functions, 'parameters'),
      classLines: rank(classes, LINES),
      classMembers: rank(classes, 'members'),
    },
    functions,
    classes,
    unparsed,
  };
}
