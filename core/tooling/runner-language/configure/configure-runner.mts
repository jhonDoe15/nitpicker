import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { textOf } from '../../../../shared/values/readers.mts';
import type {
  ConfigureOptions,
  InvocationContext,
  LanguageConfiguration,
  RunnerAnalyzer,
} from './configure-types.mts';
import { withLegacyInventory } from '../../../../shared/inventory/legacy-inventory.mts';
import { runnerArguments } from './runner-options.mts';

type ProjectConfigs = {
  readonly directories: readonly string[];
  readonly files: readonly string[];
  readonly declared: string | undefined;
};

function filesUnder(root: string, directory: string): string[] {
  const base = path.resolve(root);
  const absolute = path.resolve(base, directory);
  if (!absolute.startsWith(base + path.sep)) {
    return [];
  }
  if (!existsSync(absolute)) {
    return [];
  }
  return readdirSync(absolute, { withFileTypes: true, recursive: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.relative(root, path.join(entry.parentPath, entry.name)))
    .sort();
}

function hashWithProjectConfigs(
  configurationHash: string,
  policyRoot: string,
  { directories, files, declared }: ProjectConfigs,
): string {
  const hash = createHash('sha256').update(configurationHash);
  if (declared !== undefined) {
    hash.update(`declared\0${declared}\0`);
  }
  const named = [
    ...directories.flatMap((directory) => filesUnder(policyRoot, directory)),
    ...files.map((file) => path.relative(policyRoot, file)),
  ];
  for (const file of named) {
    const absolute = path.resolve(policyRoot, file);
    if (existsSync(absolute)) {
      const content = readFileSync(absolute);
      hash.update(`${file}\0${String(content.length)}\0`).update(content);
    }
  }
  return hash.digest('hex');
}

function hashWithArguments(configurationHash: string, adapterArguments: string[]): string {
  return adapterArguments.length === 0
    ? configurationHash
    : createHash('sha256')
        .update(configurationHash)
        .update(JSON.stringify(adapterArguments))
        .digest('hex');
}

function liveRootArguments({ snapshot = 'head', liveProjectRoot }: InvocationContext): string[] {
  return snapshot !== 'head' || liveProjectRoot === undefined
    ? []
    : ['--live-root', liveProjectRoot];
}

function contextArguments(context: InvocationContext): string[] {
  return [
    '--snapshot',
    context.snapshot ?? 'head',
    ...(context.projectPolicyRoot === undefined
      ? []
      : ['--policy-root', context.projectPolicyRoot]),
    ...(context.baselineRoot === undefined ? [] : ['--baseline-root', context.baselineRoot]),
    ...liveRootArguments(context),
    ...(context.logRoot === undefined
      ? []
      : ['--log-root', context.logRoot, '--log-label', textOf(context.logLabel)]),
  ];
}

function configurationResolver<Options extends ConfigureOptions>(
  configurationHash: string,
  { tools = {}, styleFiles }: Options,
  language: LanguageConfiguration<Options>,
): Pick<RunnerAnalyzer, 'resolveConfigurationHash'> {
  const directories = language.projectConfigDirectories?.(tools) ?? [];
  const declared = language.declaredDigest?.(tools);
  if (directories.length === 0 && styleFiles === undefined && declared === undefined) {
    return {};
  }
  return {
    resolveConfigurationHash: (policyRoot: string) =>
      hashWithProjectConfigs(configurationHash, policyRoot, {
        directories,
        files: styleFiles?.(policyRoot) ?? [],
        declared: declared?.(policyRoot),
      }),
  };
}

export function configureRunnerAnalyzer<Options extends ConfigureOptions>(
  analyzer: RunnerAnalyzer,
  options: Options,
  language: LanguageConfiguration<Options> = {},
): RunnerAnalyzer {
  const { legacyInventory } = options;
  const adapterArguments = runnerArguments(options, language);
  if (adapterArguments.length === 0 && legacyInventory === undefined) {
    return analyzer;
  }
  const configurationHash = hashWithArguments(analyzer.configurationHash, adapterArguments);
  const configured: RunnerAnalyzer = {
    ...analyzer,
    configurationHash,
    ...configurationResolver(configurationHash, options, language),
    createInvocation: (context: InvocationContext) => {
      const invocation = analyzer.createInvocation(context);
      return {
        ...invocation,
        args: [
          ...invocation.args,
          ...adapterArguments,
          ...contextArguments(context),
          ...(language.movesArguments?.(analyzer, context) ?? []),
        ],
      };
    },
  };
  return legacyInventory === undefined
    ? configured
    : withLegacyInventory(configured, legacyInventory);
}
