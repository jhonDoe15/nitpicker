import { fieldOf, messageOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import {
  ignoredConfigNotice,
  precedenceLayers,
} from '../../../../../shared/conventions/tool-precedence.mts';
import type { ToolPolicy } from '../../project-tools/typed/tool-types.mts';
import type { RetryRead } from '../project-config-types.mts';
import { TESTS_TOOL, readRunnerRetry } from './test-runner-config.mts';
import { retryValues } from './test-retry.mts';

const RETRY_SETTINGS: Readonly<Record<string, string>> = { vitest: 'test.retry', mocha: 'retries' };

function retries(retry: unknown): number {
  return numberOr(fieldOf(retryValues(retry), 'retry'), 0);
}

function ignoredProjectNotice(name: string, file: string): string {
  return (
    `Ignoring test.retry of the Vitest project "${name}" in ${file}; ` +
    'with the opt-in only test.retry of the root config applies, to every project'
  );
}

type Readable = { failure: string } | (({ runner: string } & RetryRead) & { failure?: undefined });

function readable(projectRoot: string, runner: string | undefined): Readable {
  try {
    return readRunnerRetry(projectRoot, { configuredRunner: runner });
  } catch (error) {
    return { failure: messageOf(error) };
  }
}

function measuresNoTests(config: ToolPolicy): boolean {
  return (config.disable ?? []).includes('coverage');
}

export function testsIgnoredNotices({
  config,
  projectRoot,
}: {
  readonly config: ToolPolicy;
  readonly projectRoot: string;
}): string[] {
  const settings = config.tools?.[TESTS_TOOL];
  const layers = precedenceLayers(settings?.precedence);
  if (measuresNoTests(config) || layers.nitpickerFirst) {
    return [];
  }
  const found = readable(projectRoot, settings?.runner);
  if (found.failure !== undefined) {
    return [];
  }
  return [...(layers.usesProject ? [] : rootRetryNotices(found)), ...projectRetryNotices(found)];
}

type Read = { runner: string } & RetryRead;

function rootRetryNotices({ runner, file, retry }: Read): string[] {
  return retries(retry) === 0
    ? []
    : [ignoredConfigNotice(`${String(RETRY_SETTINGS[runner])} in ${file}`, TESTS_TOOL)];
}

function projectRetryNotices({ file, ignored }: Read): string[] {
  return (ignored ?? [])
    .filter((entry) => retries(fieldOf(entry, 'retry')) > 0)
    .map((entry) => ignoredProjectNotice(textOf(fieldOf(entry, 'name')), file));
}
