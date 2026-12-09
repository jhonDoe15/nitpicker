import { readLayout } from '../../rules/typed/policy-views.mts';
import { projectRelative, runnerOf } from '../../rules/runner-apis/runner-option.mts';
import { closureUsesDom } from '../../rules/test-runtime/environment/module-closure.mts';
import {
  bundlerAliases,
  DOM_ENVIRONMENTS,
  projectSetupUsesDom,
  type EnvironmentOptions,
} from '../../rules/test-runtime/environment/no-unused-dom-environment.mts';
import type { FactProject } from '../typed/rule-facts.mts';

const layout = readLayout();

type Asked = EnvironmentOptions & {
  readonly cwd?: string;
  readonly specifiers?: readonly string[];
};

function isOptions(value: unknown): value is Asked {
  return typeof value === 'object' && value !== null;
}

function optionsOf(options: readonly unknown[]): EnvironmentOptions {
  const [first] = options;
  return isOptions(first) ? first : {};
}

function parsed(value: string): Asked {
  const found: unknown = JSON.parse(value);
  return isOptions(found) ? found : {};
}

function setupFact(config: EnvironmentOptions, root: string): string {
  const pending =
    DOM_ENVIRONMENTS.has(config.environment ?? '') && (config.setupFiles ?? []).length > 0;
  return pending ? JSON.stringify({ ...config, cwd: root }) : '';
}

export function domEnvironmentFacts(
  filename: string,
  options: readonly unknown[],
  project: FactProject,
): Record<string, string> {
  const config = optionsOf(options);
  if (!layout.isRunnableTestFile(projectRelative(filename, project.root))) {
    return { runnable: 'false' };
  }
  return {
    runnable: 'true',
    runner: runnerOf({ options }),
    environment: config.environment ?? '',
    ...(config.globalDom === undefined ? {} : { 'global-dom': config.globalDom }),
    aliases: JSON.stringify(config.aliases ?? []),
    setup: setupFact(config, project.root),
  };
}

export const domEnvironmentConditions = {
  'closure-without-dom': (value: string, filename: string): boolean => {
    const asked = parsed(value);
    return closureUsesDom(filename, asked.specifiers ?? [], bundlerAliases(asked)) === false;
  },
  'setup-without-dom': (value: string): boolean => {
    const { cwd = '', ...config } = parsed(value);
    return !projectSetupUsesDom(config, cwd, bundlerAliases(config));
  },
};
