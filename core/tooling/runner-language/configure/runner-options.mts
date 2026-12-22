import { textOf } from '../../../../shared/values/readers.mts';
import type {
  ConfigureOptions,
  ExceptionEntry,
  LanguageConfiguration,
} from './configure-types.mts';
import { precedenceToolNames } from '../precedence-tools.mts';

const FILE_LIMIT_THRESHOLDS: readonly string[] = [
  'fileLines',
  'testFileLines',
  'lineLength',
  'folderFiles',
  'folderDepth',
  'classMethods',
  'classFields',
  'inheritanceDepth',
];
const TEST_TIME_THRESHOLDS: readonly string[] = ['unitTestSeconds', 'integrationTestSeconds'];

function chosenThresholds(
  thresholds: Readonly<Record<string, unknown>>,
  keys: readonly string[],
): Record<string, unknown> | undefined {
  const limits = keys.flatMap((key) => {
    const limit = thresholds[key];
    return limit === undefined ? [] : [[key, limit] as const];
  });
  return limits.length === 0 ? undefined : Object.fromEntries(limits);
}

function exceptionArgument({ rule, paths, function: functionName }: ExceptionEntry): string {
  return JSON.stringify({
    rule,
    paths,
    ...(functionName === undefined ? {} : { function: functionName }),
  });
}

function limitArguments(
  thresholds: Readonly<Record<string, unknown>>,
  exclude: readonly string[],
): string[] {
  const fileLimits = chosenThresholds(thresholds, FILE_LIMIT_THRESHOLDS);
  const testSeconds = chosenThresholds(thresholds, TEST_TIME_THRESHOLDS);
  return [
    ...(thresholds['crapLimit'] === undefined
      ? []
      : ['--crap-limit', textOf(thresholds['crapLimit'])]),
    ...exclude.flatMap((glob) => ['--exclude', glob]),
    ...(fileLimits === undefined ? [] : ['--file-limits', JSON.stringify(fileLimits)]),
    ...(testSeconds === undefined ? [] : ['--test-seconds', JSON.stringify(testSeconds)]),
  ];
}

function consoleArguments({ testConsole = {}, exceptions = [] }: ConfigureOptions): string[] {
  return [
    ...(testConsole.allow === undefined
      ? []
      : ['--test-console-allow', JSON.stringify(testConsole.allow)]),
    ...exceptions.flatMap((exception) => ['--exception', exceptionArgument(exception)]),
  ];
}

function switchArguments({ mutationOff = false, buildOff = false }: ConfigureOptions): string[] {
  return [...(mutationOff ? ['--mutation', 'off'] : []), ...(buildOff ? ['--build', 'off'] : [])];
}

function precedenceArguments({ duplicates = {}, tools = {} }: ConfigureOptions): string[] {
  return [
    ...(duplicates.skippedFolders === undefined
      ? []
      : ['--duplicate-skipped-folders', JSON.stringify(duplicates.skippedFolders)]),
    ...precedenceToolNames().flatMap((tool) => {
      const setting = tools[tool];
      return setting === undefined ? [] : [`--${tool}-precedence`, setting.precedence.join(',')];
    }),
  ];
}

export function runnerArguments<Options extends ConfigureOptions>(
  options: Options,
  language: LanguageConfiguration<Options>,
): string[] {
  const { thresholds = {}, exclude = [] } = options;
  return [
    ...limitArguments(thresholds, exclude),
    ...consoleArguments(options),
    ...(language.formatterArguments?.(options) ?? []),
    ...switchArguments(options),
    ...(language.buildArguments?.(options) ?? []),
    ...precedenceArguments(options),
  ];
}
