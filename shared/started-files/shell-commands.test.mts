import { describe, expect, it } from 'vitest';
import { shellCommands } from './shell-commands.mts';

const directoryOf = (command: string) =>
  shellCommands(command).map(({ tokens, directory }) => [tokens.join(' '), directory]);

describe('shellCommands', () => {
  it('follows relative directory changes', () => {
    expect(directoryOf('cd a; cd b && ls -l')).toEqual([['ls -l', 'a/b']]);
    expect(shellCommands('make', 'base')).toEqual([{ tokens: ['make'], directory: 'base' }]);
  });

  it.each(['cd /abs; ls', 'cd; ls', 'cd $HOME; ls', 'cd /x; cd y; ls'])(
    'drops commands after a directory change it cannot resolve: %s',
    (command) => {
      expect(directoryOf(command)).toEqual([]);
    },
  );

  it('skips echo and printf', () => {
    expect(directoryOf('echo hi; printf x | cat')).toEqual([['cat', '']]);
  });

  it('ends a comment at the newline and keeps a hash inside a word', () => {
    expect(directoryOf('ls # note; x\nwhoami a#b')).toEqual([
      ['ls', ''],
      ['whoami a#b', ''],
    ]);
  });

  it('keeps quoted text as one word, including an empty one and the other quote', () => {
    expect(shellCommands(`ls "" 'a-"b"' c"d"`)).toEqual([
      { tokens: ['ls', '', 'a-"b"', 'cd'], directory: '' },
    ]);
  });

  it('reads the commands of a nested script in its directory', () => {
    expect(directoryOf('bash -c "cd sub && make"')).toEqual([
      ['bash -c cd sub && make', ''],
      ['make', 'sub'],
    ]);
  });
});
