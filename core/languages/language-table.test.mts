import { describe, expect, it } from 'vitest';
import { languageEntry, loadedEntries, presetReady, withLanguages } from './language-table.mts';

describe('the language table', () => {
  it('runs a preset of core at once and loads nothing for it', () => {
    expect([
      presetReady('typescript'),
      languageEntry('typescript'),
      withLanguages([undefined], () => 1),
    ]).toEqual([true, undefined, 1]);
  });

  it('refuses the entry of a language that was not loaded', () => {
    expect(presetReady('go')).toBe(false);
    expect(() => languageEntry('go')).toThrow(
      'the go language was not loaded before the go preset ran',
    );
  });

  it('loads a language before the run that needs it, then runs at once', async () => {
    const first = withLanguages(['go'], () => 'loaded');

    expect(first).toBeInstanceOf(Promise);
    expect(await first).toBe('loaded');
    expect(withLanguages(['go'], () => 'again')).toBe('again');
    expect(loadedEntries()).toEqual([languageEntry('go')]);
  });
});
