import { describe, expect, it } from 'vitest';
import { GO_ANALYZER_COMMAND } from '../../languages/go/catalog/go-config.mts';
import { RUST_ANALYZER_COMMAND, RUST_PRESET } from '../../languages/rust/catalog/rust-config.mts';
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
  it.each([
    ['go', GO_ANALYZER_COMMAND, 'Go'],
    [RUST_PRESET, RUST_ANALYZER_COMMAND, 'Rust'],
  ])('loads the %s language and runs its %s command', async (preset, name, language) => {
    const run = cliWith([]);
    const command = languageCommand(preset, name);

    const exitCode = await command(run.cli);

    expect({
      exitCode,
      stdout: run.stdout,
      failed: run.stderr.join('').startsWith(`${language} analyzer failed`),
    }).toEqual({
      exitCode: 2,
      stdout: [],
      failed: true,
    });
  });
});

describe('entryCommand', () => {
  it('names the command that no loaded entry runs', () => {
    expect(() => entryCommand(undefined, GO_ANALYZER_COMMAND)).toThrow(
      `no loaded language entry runs the ${GO_ANALYZER_COMMAND} command`,
    );
  });
});

describe('entryDescriber', () => {
  it('describes a project with the Go entry, and refuses a language that is not loaded', () => {
    expect(entryDescriber(goEntry)('.').preset).toBe('go');
    expect(() => entryDescriber(undefined)).toThrow(
      'no loaded language entry describes this project',
    );
  });
});
