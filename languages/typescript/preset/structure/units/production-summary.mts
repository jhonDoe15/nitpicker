import type {
  AnalysisClass,
  AnalysisFunction,
  Distribution,
  Measured,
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

function distribution(entries: readonly Measured[], property: Metric): Distribution {
  const values = entries.map((entry) => entry[property] ?? 0);
  return {
    p50: percentile(values, MEDIAN),
    p90: percentile(values, NINETIETH),
    p95: percentile(values, NINETY_FIFTH),
    max: values.length === 0 ? undefined : largest(values),
  };
}

function rank<Entry extends Ranked>(entries: readonly Entry[], property: Metric): Entry[] {
  return [...entries]
    .sort(
      (left, right) =>
        (right[property] ?? 0) - (left[property] ?? 0) ||
        left.source.localeCompare(right.source) ||
        (left.function ?? left.class ?? '').localeCompare(right.function ?? right.class ?? ''),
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
