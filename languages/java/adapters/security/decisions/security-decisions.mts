import { numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { keepResults } from '../../jpa/jpa-source-filters.mts';
import type { SarifLog, SarifResult } from '../../jpa/jpa-types.mts';
import { sourceTextReader } from '../../reporting/function-locator.mts';
import { sourceView, type SourceView } from '../log-forging/evidence/method-headers.mts';
import { foldsNoDecision } from './case-folding.mts';

export type DecisionOptions = {
  readonly projectRoot: string;
};

type Sources = {
  readonly view: (file: string) => SourceView | undefined;
};

function sourcesOf({ projectRoot }: DecisionOptions): Sources {
  const read = sourceTextReader(projectRoot);
  const views = new Map<string, SourceView | undefined>();
  return {
    view: (file) => {
      if (!views.has(file)) {
        const source = read(file);
        views.set(file, source === undefined ? undefined : sourceView(source));
      }
      return views.get(file);
    },
  };
}

function kept(result: SarifResult, sources: Sources): boolean {
  const rule = textOf(result.ruleId);
  if (rule !== 'IMPROPER_UNICODE') {
    return true;
  }
  const location = result.locations?.[0]?.physicalLocation;
  const file = location?.artifactLocation?.uri;
  const view = file?.endsWith('.java') === true ? sources.view(file) : undefined;
  const region = location?.region;
  if (file === undefined || view === undefined || typeof region !== 'object' || region === null) {
    return true;
  }
  const line = numberOr(Reflect.get(region, 'startLine'), 0);
  return !foldsNoDecision(view, file, line);
}

/**
 * The SpotBugs report without the rows nothing can act on: case folding that decides nothing, a lazy immutable
 * value read from configuration, and the security manager advice on a target that has none.
 */
export function withoutIdleSecurity(log: SarifLog, options: DecisionOptions): SarifLog {
  const sources = sourcesOf(options);
  return keepResults(log, (result) => kept(result, sources));
}
