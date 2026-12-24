import { describe, expect, it } from 'vitest';
import { runSupported } from './run-supported.mts';

const CURRENT = { node: process.versions.node };

async function run(load: () => Promise<{ runCli: () => unknown }>, versions = CURRENT) {
  const chunks: string[] = [];
  const stderr = { write: (text: string) => chunks.push(text) };
  const code = await runSupported(stderr, load, versions);
  return { code, printed: chunks.join('') };
}

const loaded = () => Promise.resolve({ runCli: () => 0 });

describe('runSupported', () => {
  it('runs the loaded command line on a supported Node.js', async () => {
    expect(await run(loaded)).toEqual({ code: 0, printed: '' });
  });

  it.each([
    ['an old Node.js', { node: '1.0.0' }, /^nitpicker needs Node\.js [^\n]+\n$/u],
    ['Bun', { ...CURRENT, bun: '1.4.2' }, /^nitpicker does not run on Bun 1\.4\.2[^\n]+\n$/u],
  ])('refuses %s without loading the command line', async (_name, versions, message) => {
    const result = await run(() => Promise.reject(new Error('loaded')), versions);

    expect([result.code, message.test(result.printed)]).toEqual([2, true]);
  });

  it('says which Node.js could not load the command line', async () => {
    const result = await run(() => Promise.reject(new SyntaxError('no such export')));

    expect([
      result.code,
      /could not load on Node\.js \S+: no such export\./u.test(result.printed),
    ]).toEqual([2, true]);
  });

  it('passes on any other load failure', async () => {
    await expect(run(() => Promise.reject(new Error('broken install')))).rejects.toThrow(
      'broken install',
    );
  });
});
