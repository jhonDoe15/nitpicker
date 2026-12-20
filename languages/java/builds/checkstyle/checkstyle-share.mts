import {
  checkModules,
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  withCheckModules,
  withGuardChecks,
  type Formatting,
} from './checkstyle-config.mts';
import { unformattedCheckstyle } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';

export type CheckstyleShare = {
  readonly engine: string;
  readonly checkstyle: string | undefined;
};

const UNFORMATTED_INDENTATIONS = [undefined, 'tab', '4'] as const;

export function checkstyleShare(
  config: string,
  bundled: string,
  guards: readonly string[],
): CheckstyleShare | undefined {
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
    return undefined;
  }
  const answered = new Set(checkModules(formatted));
  const checkstyle = withCheckModules(config, (module) => !answered.has(module));
  return {
    engine: withCheckModules(config, (module) => answered.has(module)),
    checkstyle: checkModules(checkstyle).length > 0 ? checkstyle : undefined,
  };
}
