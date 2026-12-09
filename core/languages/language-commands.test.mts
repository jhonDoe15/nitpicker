import { describe, expect, it } from 'vitest';
import { entry as goEntry } from '../../languages/go/entry.mts';
import { entryCommand, entryDescriber, languageCommand } from './language-commands.mts';

function cliWith(commandArguments: readonly string[]) {
  const stdout: string[] = [];
  const stderr: string[] = [];
  return {
    cli: {
      commandArguments,
      stdout: { write: (text: string) => stdout.push(text) },
      stderr: { write: (text: string) => stderr.push(text) },
      environment: {},
    },
    stdout,
    stderr,
  };
}

describe('languageCommand', () => {
  it('has no command for a name that no language runs', () => {
    expect(languageCommand('snapshot')).toBeUndefined();
  });

  it('loads the Go language and runs its analyzer command', async () => {
    const run = cliWith([]);
    const command = languageCommand('go-analyzer');

    const exitCode = await command?.(run.cli);

    expect({
      exitCode,
      stdout: run.stdout,
      failed: run.stderr.join('').startsWith('Go analyzer failed'),
    }).toEqual({
      exitCode: 2,
      stdout: [],
      failed: true,
    });
  });
});

describe('entryCommand', () => {
  it('names the command that no loaded entry runs', () => {
    expect(() => entryCommand(undefined, 'go-analyzer')).toThrow(
      'no loaded language entry runs the go-analyzer command',
    );
  });
});

describe('entryDescriber', () => {
  it('says that the Go entry describes no project for init', () => {
    expect(() => entryDescriber(goEntry)).toThrow(
      'no loaded language entry describes this project',
    );
  });
});
