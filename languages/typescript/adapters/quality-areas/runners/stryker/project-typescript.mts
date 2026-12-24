import { listOf } from '../../../../../../shared/values/readers.mts';
import type { StrykerConfig } from '../../../../preset/project-configs/project-config-types.mts';
import { KEEP_PROJECT_TYPESCRIPT } from '../../../../typescript-api/api-redirect.mts';

const KEEP_IN_TEST_PROCESS = `--import=data:text/javascript,${encodeURIComponent(
  `process.env.${KEEP_PROJECT_TYPESCRIPT}='1'`,
)}`;

export function keepingProjectTypeScriptInTests(config: StrykerConfig): StrykerConfig {
  return {
    ...config,
    testRunnerNodeArgs: [...listOf(config['testRunnerNodeArgs']), KEEP_IN_TEST_PROCESS],
  };
}

export function redirectedForChecker(
  environment: Readonly<Record<string, string | undefined>>,
): Record<string, string | undefined> {
  return { ...environment, [KEEP_PROJECT_TYPESCRIPT]: '' };
}
