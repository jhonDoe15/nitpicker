import { describe, expect, it } from 'vitest';
import { analyzeGoSnapshot, runGoCli } from './go-runner.mts';
import { linkSentence as untypedLinkSentence } from '../../../shared/messages/test-support/link-sentence.mts';
import type { Spawn } from './go-types.mts';

const linkSentence: (anchor: string) => string | undefined = untypedLinkSentence;

function messagesOf(spawn: Spawn) {
  return analyzeGoSnapshot({ projectRoot: process.cwd(), spawn, environment: {} }).findings.map(
    ({ rule, message }) => ({ rule, message }),
  );
}

describe('the Go tool errors', () => {
  it('link the entry for a go that is not on the PATH', () => {
    const missing: Spawn = () => ({
      error: Object.assign(new Error('spawn go ENOENT'), { code: 'ENOENT' }),
    });

    expect(messagesOf(missing)).toEqual([
      {
        rule: 'go-missing',
        message:
          'go was not found on the PATH: install Go (https://go.dev/dl/) or put its bin folder on the PATH. ' +
          String(linkSentence('goMissing')),
      },
    ]);
  });

  it('link the entry for a go command that exits with an error', () => {
    const failing: Spawn = (_program, arguments_) =>
      arguments_[0] === 'version'
        ? { status: 0, stdout: 'go version go1.26.0 linux/amd64\n', stderr: '' }
        : { status: 1, stdout: '', stderr: 'go: errors parsing go.mod' };

    const [first] = messagesOf(failing);

    expect(first?.rule).toBe('go-env-failed');
    expect(first?.message).toBe(
      `go env exited 1:\ngo: errors parsing go.mod\n${String(linkSentence('goModuleFails'))}`,
    );
  });
});

describe('a Go run that stops outside its steps', () => {
  function failureFrom(thrown: unknown) {
    const settings = {
      get formatters(): never {
        throw thrown;
      },
    };
    const { findings } = analyzeGoSnapshot({
      projectRoot: process.cwd(),
      settings,
      environment: {},
    });
    return findings.map(({ rule, message }) => [rule, message.split('\n')[0]]);
  }

  it('keeps the rule of the failure', () => {
    expect(failureFrom(Object.assign(new Error('bad config'), { rule: 'go-config' }))).toEqual([
      ['go-config', 'bad config'],
    ]);
  });

  it('reports anything else thrown as a failed run', () => {
    expect(failureFrom('out of memory')).toEqual([['go-failed', 'out of memory']]);
  });

  it('refuses a part it does not have', () => {
    let stderr = '';
    const status = runGoCli({
      commandArguments: ['--project-root', process.cwd(), '--part', 'lint'],
      stdout: { write: () => undefined },
      stderr: { write: (text) => (stderr += text) },
      environment: {},
    });
    expect([status, stderr]).toEqual([
      2,
      'Go analyzer failed: --part must be one of: go, mutation\n',
    ]);
  });
});
