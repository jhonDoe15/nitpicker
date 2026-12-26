import {
  checkModules,
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  withCheckModules,
  withGuardChecks,
  type Formatting,
} from './checkstyle-config.mts';
import { projectShare, type ProjectLayer } from './project/project-share.mts';
import type { RowTest } from './project/project-filters.mts';
import { unformattedCheckstyle } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';

export type CheckstyleShare = {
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

const UNFORMATTED_INDENTATIONS = [undefined, 'tab', '4'] as const;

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
  function unformatted(indentation: string | undefined): string {
    return written(unformattedCheckstyle(nitpicker, indentation), 'unformatted');
  }
  const formatted = written(nitpicker, 'formatted');
  if (
    config !== formatted &&
    config !== written(nitpicker, 'spring') &&
    !UNFORMATTED_INDENTATIONS.some((indentation) => config === unformatted(indentation))
  ) {
    return project === undefined
      ? undefined
      : projectShare({ config, answered: formatted, ...project });
  }
  const answered = new Set(checkModules(formatted));
  const checkstyle = withCheckModules(config, (module) => !answered.has(module));
  return {
    engine: withCheckModules(config, (module) => answered.has(module)),
    checkstyle: checkModules(checkstyle).length > 0 ? checkstyle : undefined,
  };
}
