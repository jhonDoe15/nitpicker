import { describe, expect, it } from 'vitest';
import { wordsOfCamelCase, wordsOfKebab } from './words.mts';

describe('rule names as words', () => {
  it('splits a camel-case name, keeping acronyms together', () => {
    expect(wordsOfCamelCase('UnusedPrivateField')).toBe('Unused private field');
    expect(wordsOfCamelCase('HTTPServerError')).toBe('Http server error');
    expect(wordsOfCamelCase('MD5Hash')).toBe('Md5 hash');
  });

  it('splits a kebab-case name', () => {
    expect(wordsOfKebab('domain-does-not-import-adapters')).toBe('Domain does not import adapters');
  });
});
