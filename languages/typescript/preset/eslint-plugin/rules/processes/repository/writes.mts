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

function oneOf(value: string | undefined, choices: readonly string[]): boolean {
  return value !== undefined && choices.includes(value);
}

export function writes(command: string, rest: Words): boolean {
  function has(flags: readonly string[]): boolean {
    return rest.some((argument) => argument !== undefined && flags.includes(flagOf(argument)));
  }
  const operands = operandsOf(rest, []);
  const [first] = operands;
  if (first === 'prune' && PRUNING.has(command) && has(['--dry-run', '-n'])) {
    return false;
  }
  switch (command) {
    case 'config': {
      return configWrites(rest, has);
    }
    case 'init': {
      return !(has(['--bare']) && namesAFolder(command, rest));
    }
    case 'branch': {
      return has(BRANCH_EDITS) || (!has(BRANCH_LISTINGS) && operands.length > 0);
    }
    case 'tag': {
      return has(TAG_EDITS) || (!has(TAG_LISTINGS) && operands.length > 0);
    }
    case 'remote': {
      return first !== undefined && REMOTE_EDITS.has(first);
    }
    case 'stash': {
      return first !== 'list' && first !== 'show';
    }
    case 'worktree': {
      return first !== 'list';
    }
    case 'symbolic-ref': {
      return operands.length > 1 || has(['--delete', '-d']);
    }
    case 'replace': {
      return !has([LIST, '-l']) && operandsOf(rest, ['--format']).length > 0;
    }
    case 'notes': {
      return oneOf(first, ['add', 'append', 'copy', 'prune', 'remove']);
    }
    case 'reflog': {
      return oneOf(first, ['delete', 'expire']);
    }
    case 'submodule': {
      return oneOf(first, ['add', 'deinit', 'init', 'sync', 'update']);
    }
    default: {
      return !isDry(command, rest, has) && ALWAYS.has(command);
    }
  }
}

export function usesIndex(command: string): boolean {
  return INDEX.has(command);
}

export function namesAFolder(command: string, rest: Words): boolean {
  return command === 'init' && operandsOf(rest, INIT_VALUED).length > 0;
}
