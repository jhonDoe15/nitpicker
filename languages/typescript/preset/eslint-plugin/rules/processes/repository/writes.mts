const ALWAYS = new Set([
  'add',
  'am',
  'apply',
  'checkout',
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
  'rebase',
  'reset',
  'restore',
  'revert',
  'rm',
  'switch',
  'update-index',
  'update-ref',
  'worktree',
]);

const CONFIG_EDITS = ['--unset', '--unset-all', '--add', '--remove-section', '--rename-section'];
const CONFIG_READS = ['--get', '--get-all', '--get-regexp', '--list', '-l', '--show-origin'];
const CONFIG_ELSEWHERE = ['--global', '--system', '--file'];
const LISTINGS = [
  '-a',
  '-l',
  '-r',
  '--contains',
  '--list',
  '--merged',
  '--no-merged',
  '--points-at',
  '--show-current',
];
const REMOTE_EDITS = new Set(['add', 'prune', 'remove', 'rename', 'rm', 'set-url']);
const NAME_EDITS = ['-d', '-D', '-m', '-M'];

export function writes(command: string, rest: readonly (string | undefined)[]): boolean {
  const has = (flags: readonly string[]) =>
    rest.some((argument) => argument !== undefined && flags.includes(argument));
  const operands = rest.filter((argument) => !argument?.startsWith('-'));
  const [first] = operands;
  switch (command) {
    case 'config': {
      return (
        !has(CONFIG_ELSEWHERE) && !has(CONFIG_READS) && (has(CONFIG_EDITS) || operands.length > 1)
      );
    }
    case 'branch':
    case 'tag': {
      return !has(LISTINGS) && (operands.length > 0 || has(NAME_EDITS));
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
      return operands.length > 1;
    }
    default: {
      return ALWAYS.has(command);
    }
  }
}
