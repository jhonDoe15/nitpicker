const APPLY = 'apply';
const PRUNE = 'prune';
const DELETE = '--delete';
const FORMAT = '--format';
const ALWAYS = new Set([
  'add',
  'am',
  APPLY,
  'checkout',
  'checkout-index',
  'cherry-pick',
  'clean',
  'commit',
  'commit-tree',
  'fetch',
  'gc',
  'init',
  'merge',
  'mv',
  'pull',
  'push',
  'read-tree',
  'rebase',
  'reset',
  'restore',
  'revert',
  'rm',
  'switch',
  'update-index',
  'update-ref',
]);
const INDEX = new Set([
  'add',
  'am',
  APPLY,
  'checkout',
  'checkout-index',
  'cherry-pick',
  'commit',
  'merge',
  'mv',
  'pull',
  'read-tree',
  'rebase',
  'reset',
  'restore',
  'revert',
  'rm',
  'switch',
  'update-index',
]);
const SHORT_OPTIONS = /^-\p{L}+$/u;
const LIST = '--list';
const DRY_RUN_SHORT = new Set(['add', 'clean', 'mv', 'push', 'rm']);
const APPLY_CHECKS = ['--check', '--numstat', '--stat', '--summary'];

const CONFIG_EDITS = [
  '--add',
  '--remove-section',
  '--rename-section',
  '--replace-all',
  '--unset',
  '--unset-all',
  'unset',
];
const CONFIG_READS = [
  '--get',
  '--get-all',
  '--get-color',
  '--get-colorbool',
  '--get-regexp',
  '--get-urlmatch',
  LIST,
  '-l',
  '--show-origin',
];
const CONFIG_ELSEWHERE = ['--file', '--global', '--system', '-f'];
const CONFIG_VALUED = ['--blob', '--default', '--type'];

const BRANCH_EDITS = [
  '--copy',
  DELETE,
  '--move',
  '--unset-upstream',
  '-C',
  '-D',
  '-M',
  '-c',
  '-d',
  '-m',
];
const BRANCH_LISTINGS = [
  '--all',
  '--contains',
  FORMAT,
  LIST,
  '--merged',
  '--no-contains',
  '--no-merged',
  '--points-at',
  '--remotes',
  '--show-current',
  '--sort',
  '-a',
  '-l',
  '-r',
  '-v',
  '-vv',
];
const TAG_EDITS = ['--annotate', DELETE, '--force', '--sign', '-a', '-d', '-f', '-m', '-s'];
const TAG_LISTINGS = [
  '--contains',
  FORMAT,
  LIST,
  '--merged',
  '--no-contains',
  '--no-merged',
  '--points-at',
  '--sort',
  '--verify',
  '-l',
  '-n',
  '-v',
];
const REMOTE_EDITS = [
  'add',
  PRUNE,
  'remove',
  'rename',
  'rm',
  'set-branches',
  'set-head',
  'set-url',
  'update',
];
const PRUNING = new Set(['notes', 'remote', 'worktree']);
const INIT_VALUED = ['--initial-branch', '--object-format', '--template', '-b'];

type Words = readonly (string | undefined)[];
type Has = (flags: readonly string[]) => boolean;

function flagOf(argument: string): string {
  const [name = argument] = argument.split('=', 1);
  return name.startsWith('-n') ? '-n' : name;
}

function operandsOf(rest: Words, valued: readonly string[]): Words {
  return rest.filter((argument, index) => {
    const before = rest[index - 1];
    return !(
      (before !== undefined && valued.includes(before)) ||
      (argument !== '-' && argument?.startsWith('-'))
    );
  });
}

function configWrites(rest: Words, has: Has): boolean {
  const operands = operandsOf(rest, CONFIG_VALUED);
  const [first] = operands;
  return (
    !has(CONFIG_ELSEWHERE) &&
    !has(CONFIG_READS) &&
    first !== 'get' &&
    first !== 'list' &&
    (has(CONFIG_EDITS) || operands.length > 1)
  );
}

function isDry(command: string, rest: Words, has: Has): boolean {
  return (
    has(['--dry-run']) ||
    (DRY_RUN_SHORT.has(command) &&
      rest.some(
        (argument) =>
          argument !== undefined && SHORT_OPTIONS.test(argument) && argument.includes('n'),
      )) ||
    (command === APPLY && has(APPLY_CHECKS))
  );
}

const WRITES_BY_COMMAND = new Map<string, (rest: Words, has: Has) => boolean>([
  ['branch', (rest, has) => has(BRANCH_EDITS) || (!has(BRANCH_LISTINGS) && namesAny(rest))],
  ['config', configWrites],
  ['init', (rest, has) => !(has(['--bare']) && namesAFolder('init', rest))],
  ['notes', (rest) => startsWithOneOf(rest, ['add', 'append', 'copy', PRUNE, 'remove'])],
  ['reflog', (rest) => startsWithOneOf(rest, ['delete', 'expire'])],
  ['remote', (rest) => startsWithOneOf(rest, REMOTE_EDITS)],
  ['replace', (rest, has) => !has([LIST, '-l']) && namesAny(rest, [FORMAT])],
  ['stash', (rest) => !startsWithOneOf(rest, ['list', 'show'])],
  ['submodule', (rest) => startsWithOneOf(rest, ['add', 'deinit', 'init', 'sync', 'update'])],
  ['symbolic-ref', (rest, has) => operandsOf(rest, []).length > 1 || has([DELETE, '-d'])],
  ['tag', (rest, has) => has(TAG_EDITS) || (!has(TAG_LISTINGS) && namesAny(rest))],
  ['worktree', (rest) => !startsWithOneOf(rest, ['list'])],
]);

function namesAny(rest: Words, valued: readonly string[] = []): boolean {
  return operandsOf(rest, valued).length > 0;
}

function startsWithOneOf(rest: Words, names: readonly string[]): boolean {
  const [first] = operandsOf(rest, []);
  return first !== undefined && names.includes(first);
}

export function writes(command: string, rest: Words): boolean {
  function has(flags: readonly string[]): boolean {
    return rest.some((argument) => argument !== undefined && flags.includes(flagOf(argument)));
  }
  if (startsWithOneOf(rest, [PRUNE]) && PRUNING.has(command) && has(['--dry-run', '-n'])) {
    return false;
  }
  const judge = WRITES_BY_COMMAND.get(command);
  return judge ? judge(rest, has) : ALWAYS.has(command) && !isDry(command, rest, has);
}

export function usesIndex(command: string): boolean {
  return INDEX.has(command);
}

export function namesAFolder(command: string, rest: Words): boolean {
  return command === 'init' && operandsOf(rest, INIT_VALUED).length > 0;
}
