import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { outsideContext } from '../processors/spotbugs-generated.mts';
import { engineSpotbugsFindingOf, spotbugsResultOf } from './spotbugs-results.mts';

/** The SARIF report of the engine's findings on the given patterns, without those inside its context folders. */
export function engineSarif(
  report: unknown,
  { patterns, contextRoots }: { patterns: readonly string[]; contextRoots: readonly string[] },
): string {
  const results = listOf(fieldOf(report, 'findings'))
    .map(engineSpotbugsFindingOf)
    .filter(({ rule }) => patterns.includes(rule))
    .filter(({ file }) => outsideContext([file], contextRoots).length > 0)
    .map(spotbugsResultOf);
  return JSON.stringify({
    version: '2.1.0',
    runs: [{ tool: { driver: { name: 'SpotBugs', rules: [] } }, results }],
  });
}
