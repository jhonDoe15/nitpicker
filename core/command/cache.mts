import { realpath } from 'node:fs/promises';
import path from 'node:path';
import { resolveProjectRoot } from '../configuration/project-checks/project-root.mts';
import { publishHeadPolicy } from '../conventions/resolve.mts';
import { presetAnalyzers, withRepositoryChecks } from '../configuration/preset-analyzers.mts';
import { configureAnalyzers } from '../configuration/configure-analyzers.mts';
import { describeConfigOverrides, loadConfig } from '../configuration/config.mts';
import { parseDrillDownOptions, unknownArgumentError } from '../diff/comparison/cli.mts';
import { didYouMean } from '../../shared/messages/closest-match.mts';
import {
  type CacheStore,
  createLayeredStore,
  resolveCacheStore,
} from '../diff/cache/cache-stores.mts';
import { publishBaseSnapshot, WITHOUT_CHANGED_TESTS } from '../diff/cache/publish-cache.mts';
import { runGit } from '../diff/git/repository/command.mts';
import { selectAnalyzers } from '../diff/execution/run-analyzers.mts';
import { selectAnalyzerShard } from '../diff/sharding/sharding.mts';
import { CACHE_PUBLISH_USAGE_TEXT } from '../help/usage-text.mts';
import {
  type Analyzer,
  type ProfiledAnalyzer,
  analyzersOf,
} from '../../shared/values/analyzers.mts';
import { textOf, textsOf } from '../../shared/values/readers.mts';
import type { TextOutput } from '../cli-context.mts';
import type { NitpickerConfig, ProjectOverlay } from '../../shared/values/config-types.mts';

const HELP = '--help';

export const CACHE_PUBLISH_OPTIONS = ['--analyzer', '--shard-count', '--shard-index', HELP];
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
  troubleshootingSentence,
} from '../../shared/messages/troubleshooting.mts';
import { typescriptRuntime } from '../languages/typescript-runtime.mts';
import { assertEnvironmentSettings } from '../configuration/environment/environment-settings.mts';

type CacheCli = {
  readonly arguments_: readonly string[];
  readonly stdout: TextOutput;
  readonly stderr: TextOutput;
  readonly environment: NodeJS.ProcessEnv;
  readonly currentProjectRoot?: string | undefined;
  readonly analyzers?: readonly Analyzer[] | undefined;
  readonly runTasks?: unknown;
  readonly configOverlay?: ProjectOverlay | undefined;
};

type ShardOptions = {
  readonly analyzerNames: readonly string[];
  readonly shardCount: number | undefined;
  readonly shardIndex: number | undefined;
};

type PublishOutcome = {
  readonly commitSha: string;
  readonly published: readonly string[];
  readonly skipped: readonly string[];
};

function selectedAnalyzers(
  configured: readonly ProfiledAnalyzer[],
  options: ShardOptions,
): Analyzer[] {
  const selected = analyzersOf(
    options.shardCount === undefined || options.shardIndex === undefined
      ? selectAnalyzers(configured, options.analyzerNames)
      : selectAnalyzerShard(configured, options.shardCount, options.shardIndex),
  );
  if (selected.length === 0) {
    throw new Error('No quality analyzers are configured.');
  }
  return selected;
}

function writableStore(projectRoot: string, cli: CacheCli): CacheStore {
  assertEnvironmentSettings(cli.environment);
  const { remote, warnings } = resolveCacheStore({ projectRoot, environment: cli.environment });
  for (const warning of warnings) {
    cli.stderr.write(`nitpicker: ${warning}\n`);
  }
  if (remote === undefined) {
    throw troubleshootingError(
      'nitpicker cache publish requires NITPICKER_CACHE_URL',
      TROUBLESHOOTING_ANCHORS.cachePublishFails,
    );
  }
  return createLayeredStore({ local: undefined, remote, writeRemote: true });
}

const CACHE_USAGE =
  'Usage: nitpicker cache publish [--analyzer <name>]... [--shard-count <n> --shard-index <i>]';

function rejectUnsupportedOptions(commandArguments: readonly string[]): void {
  const unsupported = commandArguments.find(
    (argument) => argument.startsWith('--') && !CACHE_PUBLISH_OPTIONS.includes(argument),
  );
  if (unsupported !== undefined) {
    throw unknownArgumentError(unsupported, CACHE_PUBLISH_OPTIONS, CACHE_USAGE);
  }
}

function validateCommand(commandArguments: readonly string[]): void {
  const [command, extra] = commandArguments;
  if (command === undefined) {
    throw new Error(CACHE_USAGE);
  }
  if (command !== 'publish') {
    const suggestion = didYouMean(command, ['publish'], '');
    throw new Error(
      `Unknown cache command: ${commandArguments.join(' ')}${suggestion === '' ? '.' : suggestion} ${CACHE_USAGE}`,
    );
  }
  if (extra !== undefined) {
    throw unknownArgumentError(extra, CACHE_PUBLISH_OPTIONS, CACHE_USAGE);
  }
}

function outcomeOf(published: {
  readonly commitSha: unknown;
  readonly published: unknown;
  readonly skipped: unknown;
}): PublishOutcome {
  return {
    commitSha: textOf(published.commitSha),
    published: textsOf(published.published),
    skipped: textsOf(published.skipped),
  };
}

function writeOutcome({
  stdout,
  result,
  selected,
}: {
  readonly stdout: TextOutput;
  readonly result: PublishOutcome;
  readonly selected: readonly Analyzer[];
}): number {
  const analyzersPublished = result.published.filter(
    (name) => !name.endsWith(WITHOUT_CHANGED_TESTS),
  );
  stdout.write(
    `Published ${String(analyzersPublished.length)} of ${String(selected.length)} base snapshots` +
      ` for ${result.commitSha}${result.published.length === 0 ? '' : `: ${result.published.join(', ')}`}\n`,
  );
  for (const skipped of result.skipped) {
    stdout.write(`Not published: ${skipped}\n`);
  }
  const help = troubleshootingSentence(TROUBLESHOOTING_ANCHORS.cachePublishFails);
  if (result.skipped.length > 0 && help !== undefined) {
    stdout.write(`${help}\n`);
  }
  return result.skipped.length === 0 ? 0 : 2;
}

function configuredAnalyzers(
  cli: CacheCli,
  config: NitpickerConfig,
  policy: unknown,
): readonly ProfiledAnalyzer[] {
  const { environment } = cli;
  return withRepositoryChecks(
    configureAnalyzers(presetAnalyzers(config, cli.analyzers, environment), config, {
      headPolicy: policy,
      environment,
    }),
    cli.configOverlay,
  );
}

type PublishTarget = {
  readonly config: NitpickerConfig;
  readonly projectRoot: string;
  readonly options: ShardOptions;
};

function publishedAnalyzers(
  cli: CacheCli,
  { config, projectRoot, options }: PublishTarget,
): { readonly headPolicy: unknown; readonly selected: Analyzer[] } {
  const detectedPolicy = publishHeadPolicy(config, projectRoot, {
    maven: cli.environment['NITPICKER_MAVEN'],
  });
  const headPolicy = typescriptRuntime.withProjectTestFiles(detectedPolicy, {
    projectRoot,
    liveProjectRoot: projectRoot,
    analyzers: selectedAnalyzers(configuredAnalyzers(cli, config, detectedPolicy), options),
  });
  return {
    headPolicy,
    selected: selectedAnalyzers(configuredAnalyzers(cli, config, headPolicy), options),
  };
}

export async function runCacheCommand(cli: CacheCli): Promise<number> {
  rejectUnsupportedOptions(cli.arguments_);
  const options = parseDrillDownOptions(cli.arguments_);
  const remainingArguments = textsOf(options.remainingArguments);
  if (remainingArguments.includes(HELP)) {
    cli.stdout.write(CACHE_PUBLISH_USAGE_TEXT);
    return 0;
  }
  validateCommand(remainingArguments);
  const projectRoot = textOf(
    cli.currentProjectRoot === undefined
      ? resolveProjectRoot()
      : await realpath(cli.currentProjectRoot),
  );
  const config: NitpickerConfig = loadConfig(projectRoot, { overlay: cli.configOverlay });
  const { headPolicy, selected } = publishedAnalyzers(cli, { config, projectRoot, options });
  const store = writableStore(projectRoot, cli);
  const repositoryRoot = await realpath(
    runGit(projectRoot, ['rev-parse', '--show-toplevel']).trim(),
  );
  const published = await publishBaseSnapshot({
    repositoryRoot,
    projectRelativePath: path.relative(repositoryRoot, projectRoot) || '.',
    liveProjectRoot: projectRoot,
    analyzers: selected,
    store,
    configOverrides: describeConfigOverrides(config),
    headPolicy,
    runTasks: cli.runTasks,
    warn: (message: string) => cli.stderr.write(`nitpicker: ${message}\n`),
  });
  return writeOutcome({ stdout: cli.stdout, result: outcomeOf(published), selected });
}
