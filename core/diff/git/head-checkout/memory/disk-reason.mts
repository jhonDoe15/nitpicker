import type { Environment } from '../../../../../shared/processes/environment.mts';

const GITHUB_HOSTED = 'github-hosted';
const LINT_PRESETS: ReadonlySet<string> = new Set(['typescript', 'javascript']);

/** A checkout in memory does not outlive the run, and what a build or a test writes into it takes memory too. */
export function diskReason(
  { cache, quick }: { readonly cache: boolean; readonly quick: boolean },
  environment: Environment,
  preset = '',
): string | undefined {
  if (cache && environment['RUNNER_ENVIRONMENT'] !== GITHUB_HOSTED) {
    return 'the next run reuses it';
  }
  return quick && LINT_PRESETS.has(preset)
    ? undefined
    : 'the checks of this run may build or test in it';
}
