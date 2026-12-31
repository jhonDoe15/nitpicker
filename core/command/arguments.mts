import {
  DRILL_DOWN_OPTIONS,
  type DrillDownOptions,
  parseDrillDownOptions,
  unknownArgumentError,
} from '../diff/comparison/cli.mts';
import { validateRunProfile } from '../quick/validate.mts';
import { didYouMean } from '../../shared/messages/closest-match.mts';
import { labelFilter } from '../labels/taxonomy.mts';

type BooleanOption =
  | 'all'
  | 'details'
  | 'dryRun'
  | 'fix'
  | 'help'
  | 'json'
  | 'metrics'
  | 'version'
  | 'cache'
  | 'quick'
  | 'staged';
type ValueOption = 'baseRef' | 'outputRoot' | 'verify';

type CommandOptions = Record<BooleanOption, boolean> &
  Partial<Record<ValueOption, string>> & {
    readonly paths: string[];
  };

export type ParsedArguments = CommandOptions & Omit<DrillDownOptions, 'remainingArguments'>;

const FLAGS = new Map<string, { readonly property: BooleanOption; readonly value: boolean }>([
  ['--all', { property: 'all', value: true }],
  ['--details', { property: 'details', value: true }],
  ['--dry-run', { property: 'dryRun', value: true }],
  ['--fix', { property: 'fix', value: true }],
  ['--help', { property: 'help', value: true }],
  ['--json', { property: 'json', value: true }],
  ['--metrics', { property: 'metrics', value: true }],
  ['--version', { property: 'version', value: true }],
  ['--no-cache', { property: 'cache', value: false }],
  ['--quick', { property: 'quick', value: true }],
  ['--staged', { property: 'staged', value: true }],
]);
const VALUES = new Map<string, ValueOption>([
  ['--base', 'baseRef'],
  ['--output', 'outputRoot'],
  ['--verify', 'verify'],
]);
const SUBCOMMANDS = ['aggregate', 'base', 'cache', 'doctor', 'init', 'projects', 'show'];

export const COMPARISON_OPTIONS = [...FLAGS.keys(), ...VALUES.keys(), ...DRILL_DOWN_OPTIONS];

const EXACT_RULE = /^[^/\s]+\/\S+$/u;
const VERIFY_MODES = ['narrow', 'full'];
const HELP_POINTER = 'Run nitpicker --help for the options.';

function unknownArgument(argument: string): Error {
  if (SUBCOMMANDS.includes(argument)) {
    return new Error(
      `Unknown argument: ${argument}. A subcommand goes first, as in nitpicker ${argument}. ${HELP_POINTER}`,
    );
  }
  return unknownArgumentError(argument, COMPARISON_OPTIONS, HELP_POINTER);
}

function readFlag(options: CommandOptions, argument: string): boolean {
  const flag = FLAGS.get(argument);
  if (flag !== undefined) {
    options[flag.property] = flag.value;
  }
  return flag !== undefined;
}

export function missingPathHint(argument: string): string {
  const suggestion = didYouMean(argument, [...SUBCOMMANDS, ...COMPARISON_OPTIONS], '');
  return suggestion === '' ? '' : `${suggestion} ${HELP_POINTER}`;
}

function readPath(options: CommandOptions, argument: string): boolean {
  if (argument.startsWith('-')) {
    return false;
  }
  if (SUBCOMMANDS.includes(argument)) {
    throw unknownArgument(argument);
  }
  if (argument.trim() === '') {
    throw new Error('A path argument is empty; give a file or folder');
  }
  options.paths.push(argument);
  return true;
}

function remainingOptions(commandArguments: readonly string[]): CommandOptions {
  const options: CommandOptions = {
    all: false,
    details: false,
    dryRun: false,
    fix: false,
    help: false,
    json: false,
    metrics: false,
    version: false,
    cache: true,
    quick: false,
    staged: false,
    paths: [],
  };
  const remaining = commandArguments.values();
  for (const argument of remaining) {
    if (readFlag(options, argument) || readPath(options, argument)) {
      continue;
    }
    const property = VALUES.get(argument);
    if (property === undefined) {
      throw unknownArgument(argument);
    }
    const value = remaining.next().value;
    if (value === undefined || value.startsWith('--')) {
      throw new Error(`${argument} requires a value`);
    }
    options[property] = value;
  }
  return options;
}

function validateVerify({ verify, fix }: ParsedArguments): void {
  if (verify === undefined) {
    return;
  }
  if (!fix) {
    throw new Error('--verify only works with --fix: use nitpicker --fix --verify full');
  }
  if (!VERIFY_MODES.includes(verify)) {
    throw new Error(`--verify takes ${VERIFY_MODES.join(' or ')}, not ${verify}`);
  }
}

function validateFixOptions(options: ParsedArguments): void {
  if (options.dryRun && !options.fix) {
    throw new Error('--dry-run only works with --fix: use nitpicker --fix --dry-run');
  }
  validateVerify(options);
  const unnamed = options.fix ? options.ruleFilters.filter((rule) => !EXACT_RULE.test(rule)) : [];
  if (unnamed.length > 0) {
    throw new Error(
      `--fix --rule takes the full tool/rule name of a rule (for example eslint/no-var), not ${unnamed.join(', ')}`,
    );
  }
}

function validateLabels(options: ParsedArguments): void {
  if (options.labelNames.length === 0) {
    return;
  }
  labelFilter(options.labelNames);
  if (options.fix) {
    throw new Error('--label cannot be combined with --fix: the fixers are chosen by --rule');
  }
  if (options.shardCount !== undefined) {
    throw new Error(
      '--label cannot be combined with --shard-count; shards always run every analyzer',
    );
  }
}

function validateModes(options: ParsedArguments): void {
  validateLabels(options);
  if (options.paths.length > 0 && options.shardCount !== undefined) {
    throw new Error(
      'Paths cannot be combined with --shard-count; shards always cover the whole project',
    );
  }
  validateFixOptions(options);
  if (options.all) {
    validateWholeProject(options);
  } else if (options.metrics) {
    throw new Error(
      '--metrics only works with --all; a comparison always compares the metrics and reports the ones that changed',
    );
  }
}

function validateWholeProject(options: ParsedArguments): void {
  if (options.fix && options.ruleFilters.length === 0) {
    throw new Error(
      '--fix --all rewrites the whole project, so it needs the rule to fix: use nitpicker --fix --all --rule <tool/rule>',
    );
  }
  const conflicts: readonly (readonly [boolean, string])[] = [
    [options.baseRef !== undefined, '--base'],
    [
      options.shardCount !== undefined || options.shardIndex !== undefined,
      '--shard-count or --shard-index',
    ],
    [options.deferExit, '--defer-exit'],
  ];
  for (const [selected, argument] of conflicts) {
    if (selected) {
      throw new Error(`--all cannot be combined with ${argument}`);
    }
  }
}

export function parseArguments(commandArguments: readonly string[]): ParsedArguments {
  const { remainingArguments, ...drillDown } = parseDrillDownOptions(commandArguments);
  const options = { ...remainingOptions(remainingArguments), ...drillDown };
  validateModes(options);
  validateRunProfile(options);
  return options;
}
