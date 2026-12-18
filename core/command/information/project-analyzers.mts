import { describeError } from '../../../shared/messages/error-chain.mts';
import { applyDisable, loadConfig } from '../../configuration/config.mts';
import { presetAnalyzers } from '../../configuration/preset-analyzers.mts';
import { resolveRunTarget } from '../../scope/run-target.mts';
import { missingPathHint } from '../arguments.mts';
import { analyzersOf } from '../../../shared/values/analyzers.mts';
import { textOf } from '../../../shared/values/readers.mts';
import type { CliOptions } from '../../cli-context.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';

export type InformationCli = {
  readonly environment: NodeJS.ProcessEnv;
  readonly options: Pick<CliOptions, 'paths'>;
  readonly currentProjectRoot?: string | undefined;
  readonly workingDirectory?: string | undefined;
};

type ProjectAnalyzers =
  { readonly preset: string; readonly names: readonly string[] } | { readonly error: string };

function analyzerNames(config: NitpickerConfig, environment: NodeJS.ProcessEnv): string[] {
  const builtIn = analyzersOf(
    applyDisable(presetAnalyzers(config, undefined, environment), config),
  ).map(({ name }) => name);
  return [...builtIn, ...(config.analyzers ?? []).map(({ name }) => name)];
}

type ProjectConfig = { readonly config: NitpickerConfig } | { readonly error: string };

function projectConfig(cli: InformationCli): ProjectConfig {
  try {
    const target = resolveRunTarget({
      ...cli,
      currentProjectRoot: cli.currentProjectRoot,
      workingDirectory: cli.workingDirectory,
      missingPathHint,
    });
    return { config: loadConfig(textOf(target.currentProjectRoot)) };
  } catch (error) {
    return { error: textOf(describeError(error)) };
  }
}

/** The preset of the project a command line names; undefined when its config cannot be read. */
export function projectPreset(cli: InformationCli): string | undefined {
  const read = projectConfig(cli);
  return 'config' in read ? read.config.preset : undefined;
}

export function projectAnalyzers(cli: InformationCli): ProjectAnalyzers {
  const read = projectConfig(cli);
  if ('error' in read) {
    return read;
  }
  try {
    return {
      preset: read.config.preset ?? 'typescript',
      names: analyzerNames(read.config, cli.environment),
    };
  } catch (error) {
    return { error: textOf(describeError(error)) };
  }
}
