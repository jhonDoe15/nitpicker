import { describe, expect, it } from 'vitest';
import { withoutSettledCharset } from './default-charset.mts';

const findings = [
  { tool: 'errorprone', rule: 'DefaultCharset' },
  { tool: 'spotbugs', rule: 'DM_DEFAULT_ENCODING' },
  { tool: 'errorprone', rule: 'EmptyCatch' },
];
const rules = (compiler: unknown) =>
  withoutSettledCharset(findings, compiler).map(({ rule }) => rule);

describe('the default charset by target release', () => {
  it.each([{ release: '18' }, { target: '21' }, { compilerArgs: ['--release', '25'] }])(
    'is always UTF-8 for %o',
    (compiler) => {
      expect(rules(compiler)).toEqual(['EmptyCatch']);
    },
  );

  it.each([{ release: '17' }, { target: '1.8' }, { release: '11', target: '21' }])(
    'follows the JVM for %o',
    (compiler) => {
      expect(rules(compiler)).toEqual(['DefaultCharset', 'DM_DEFAULT_ENCODING', 'EmptyCatch']);
    },
  );

  it('is unknown without a compiler', () => {
    expect(rules(undefined)).toEqual(['EmptyCatch']);
  });
});
