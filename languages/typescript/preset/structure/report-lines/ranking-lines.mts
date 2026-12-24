import type { Metric, Ranked } from '../typed/analysis-types.mts';

const METRIC_NAMES = new Map<string, Metric>([
  ['functionLines', 'lines'],
  ['functionStatements', 'statements'],
  ['functionControlNesting', 'maxControlNesting'],
  ['functionParameters', 'parameters'],
  ['classLines', 'lines'],
  ['classMembers', 'members'],
]);

export function rankingLines(rankings: Readonly<Record<string, readonly Ranked[]>>): string[] {
  return Object.entries(rankings).flatMap(([name, entries]) => {
    const metricName = METRIC_NAMES.get(name);
    const lines = entries.slice(0, 10).map((entry) => {
      const displayName = entry.function ?? entry.class;
      const metric = metricName === undefined ? undefined : entry[metricName];
      return `${String(metric)}\t${entry.source}:${String(entry.start)}\t${String(displayName)}`;
    });
    return [`\n${name}:`, ...lines];
  });
}
