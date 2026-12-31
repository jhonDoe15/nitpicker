import {
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  withGuardChecks,
  withoutSuppressedIds,
  type Formatting,
} from './checkstyle-config.mts';
import { projectShare, type ProjectLayer } from './project/project-share.mts';
import type { RowTest } from './project/project-filters.mts';
import { unformattedCheckstyle } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';

export type CheckstyleShare = {
  readonly rules: string;
  readonly engine: string;
  readonly checkstyle: string | undefined;
  readonly isSuppressed?: RowTest;
};
export type ShareRequest = {
  readonly config: string;
  readonly bundled: string;
  readonly guards: readonly string[];
  readonly project?: ProjectLayer | undefined;
};

const FORMATTED_RULES = 'Checkstyle';
const UNFORMATTED_RULES = [
  [undefined, 'CheckstyleLayout2'],
  ['4', 'CheckstyleLayout4'],
  ['tab', 'CheckstyleLayout'],
] as const;

export function checkstyleShare({
  config,
  bundled,
  guards,
  project,
}: ShareRequest): CheckstyleShare | undefined {
  const nitpicker = nitpickerCheckstyleConfig(bundled);
  function written(text: string, formatting: Formatting): string {
    return withGuardChecks(reportingCheckstyleConfig(text, formatting), guards);
  }
  const formatted = written(nitpicker, 'formatted');
  if (config === formatted || config === written(nitpicker, 'spring')) {
    return { rules: FORMATTED_RULES, engine: config, checkstyle: undefined };
  }
  const layout = UNFORMATTED_RULES.find(
    ([indentation]) =>
      config === written(unformattedCheckstyle(nitpicker, indentation), 'unformatted'),
  );
  if (layout !== undefined) {
    return {
      rules: `${FORMATTED_RULES},${layout[1]}`,
      engine: withoutSuppressedIds(config, 'unformatted'),
      checkstyle: undefined,
    };
  }
  const share = project && projectShare({ config, answered: formatted, ...project });
  return share && { rules: FORMATTED_RULES, ...share };
}
