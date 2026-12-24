import { describe, expect, it } from 'vitest';
import { messageTemplate } from './typed/message-parts.mts';
import { assertPolicy } from './typed/policy-check.mts';

describe('a message template', () => {
  it('is refused for a key that names none', () => {
    expect(() => messageTemplate('nowhere')).toThrow('"nowhere" is not a message key');
  });
});

describe('an allowed console message', () => {
  const policy = (paths: unknown) => ({ testConsole: { allow: [{ contains: 'x', paths }] } });

  it('may name its paths as globs', () => {
    expect(() => {
      assertPolicy(policy(['tests/**']));
    }).not.toThrow();
  });

  it('is refused when its paths are no globs', () => {
    expect(() => {
      assertPolicy(policy('tests/**'));
    }).toThrow('policy.testConsole.allow must be an array of { contains, paths? } entries');
  });
});
