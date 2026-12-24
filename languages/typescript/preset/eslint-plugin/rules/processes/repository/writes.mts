const ALWAYS = new Set([
  'add',
  'am',
  'apply',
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
  'apply',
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
const SHORT_DRY_RUN = /^-\p{L}*n\p{L}*$/u;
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
  '--delete',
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
  '--format',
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
const TAG_EDITS = ['--annotate', '--delete', '--force', '--sign', '-a', '-d', '-f', '-m', '-s'];
const TAG_LISTINGS = [
  '--contains',
  '--format',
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
const REMOTE_EDITS = new Set([
  'add',
  'prune',
  'remove',
  'rename',
  'rm',
  'set-branches',
  'set-head',
  'set-url',
  'update',
]);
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
      rest.some((argument) => argument !== undefined && SHORT_DRY_RUN.test(argument))) ||
    (command === 'apply' && has(APPLY_CHECKS))
  );
}

const EDITS_BY_NAME = new Map([
  ['notes', new Set(['add', 'append', 'copy', 'prune', 'remove'])],
  ['reflog', new Set(['delete', 'expire'])],
  ['remote', REMOTE_EDITS],
  ['submodule', new Set(['add', 'deinit', 'init', 'sync', 'update'])],
]);
const READS_BY_NAME = new Map([
  ['stash', new Set(['list', 'show'])],
  ['worktree', new Set(['list'])],
]);
const EDITS_BY_OPTIONS = new Map<string, (rest: Words, has: Has) => boolean>([
  ['branch', (rest, has) => has(BRANCH_EDITS) || (!has(BRANCH_LISTINGS) && namesAny(rest))],
  ['config', configWrites],
  ['init', (rest, has) => !(has(['--bare']) && namesAFolder('init', rest))],
  ['replace', (rest, has) => !has([LIST, '-l']) && namesAny(rest, ['--format'])],
  ['symbolic-ref', (rest, has) => operandsOf(rest, []).length > 1 || has(['--delete', '-d'])],
  ['tag', (rest, has) => has(TAG_EDITS) || (!has(TAG_LISTINGS) && namesAny(rest))],
]);

function namesAny(rest: Words, valued: readonly string[] = []): boolean {
  return operandsOf(rest, valued).length > 0;
}

function writesByName(command: string, [first]: Words): boolean | undefined {
  const reads = READS_BY_NAME.get(command);
  if (reads) {
    return first === undefined || !reads.has(first);
  }
  const edits = EDITS_BY_NAME.get(command);
  return edits && first !== undefined && edits.has(first);
}

export function writes(command: string, rest: Words): boolean {
  function has(flags: readonly string[]): boolean {
    return rest.some((argument) => argument !== undefined && flags.includes(flagOf(argument)));
  }
  const operands = operandsOf(rest, []);
  if (operands[0] === 'prune' && PRUNING.has(command) && has(['--dry-run', '-n'])) {
    return false;
  }
  const byOptions = EDITS_BY_OPTIONS.get(command);
  return (
    byOptions?.(rest, has) ??
    writesByName(command, operands) ??
    (ALWAYS.has(command) && !isDry(command, rest, has))
  );
}

export function usesIndex(command: string): boolean {
  return INDEX.has(command);
}

export function namesAFolder(command: string, rest: Words): boolean {
  return command === 'init' && operandsOf(rest, INIT_VALUED).length > 0;
}
