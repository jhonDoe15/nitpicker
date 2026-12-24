import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { runAdapterMain } from './adapter-main.mts';
import { readStandardInput } from './standard-input.mts';

const MODULE = fileURLToPath(import.meta.url);

function run(argv: readonly string[], main: (values: readonly string[]) => void) {
  const written: string[] = [];
  const status = runAdapterMain(
    { moduleFile: MODULE, adapter: 'demo', main },
    { argv, stderr: { write: (text) => written.push(text) } },
  );
  return { status, written };
}

describe('runAdapterMain', () => {
  it('does nothing when no script was started', () => {
    const given: string[][] = [];

    expect(run(['node'], (values) => given.push([...values]))).toEqual({
      status: undefined,
      written: [],
    });
    expect(given).toEqual([]);
  });

  it('passes the arguments on when its module was started', () => {
    const given: string[][] = [];

    run(['node', MODULE, 'one'], (values) => given.push([...values]));

    expect(given).toEqual([['one']]);
  });

  it('reports a failure with a failing status', () => {
    const failing = () => {
      throw new Error('no input');
    };

    expect(run(['node', MODULE], failing)).toEqual({
      status: 2,
      written: ['demo differential adapter failed: no input\n'],
    });
  });
});

describe('readStandardInput', () => {
  it('joins the chunks of bytes and leaves out anything else', async () => {
    async function* chunks() {
      yield Buffer.from('ab');
      yield await Promise.resolve('text');
      yield Buffer.from('c');
    }

    expect((await readStandardInput(chunks())).toString()).toBe('abc');
  });
});
