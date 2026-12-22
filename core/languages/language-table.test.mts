import { describe, expect, it } from 'vitest';
import { TYPESCRIPT_RECIPES } from '../../languages/typescript/fix/recipes/typescript-recipes.mts';
import {
  languageEntry,
  loadedEntries,
  presetReady,
  withLanguages,
  DEFAULT_PRESET,
} from './language-table.mts';
import { DESCRIPTORS, descriptorOf } from './descriptors.mts';
import { checkedLanguages, presetChecksFile } from '../projects/plan/preset-languages.mts';
import { languageFixer } from '../fix/language-fixers.mts';

describe('the language table', () => {
  it('runs a name that is no preset at once and loads nothing for it', () => {
    expect([
      presetReady('cobol'),
      languageEntry('cobol'),
      withLanguages(['cobol'], () => 1),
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

  it('serves no preset, typescript and javascript from the one TypeScript entry', async () => {
    expect(presetReady(undefined)).toBe(false);

    await withLanguages([undefined], () => undefined);

    expect([languageEntry(DEFAULT_PRESET), languageEntry('javascript')]).toEqual([
      languageEntry(undefined),
      languageEntry(undefined),
    ]);
    expect(languageEntry(undefined)?.recipes).toBe(TYPESCRIPT_RECIPES);
  });
});

describe('the descriptor and fixer lookups', () => {
  it('names no descriptor for a name that is no preset', () => {
    expect([descriptorOf('cobol'), descriptorOf(DEFAULT_PRESET)]).toEqual([
      undefined,
      DESCRIPTORS.typescript,
    ]);
  });

  it('names no checked language for a name that is no preset, and the default one for none', () => {
    expect([checkedLanguages('cobol'), checkedLanguages(undefined)]).toEqual([
      [],
      checkedLanguages(DEFAULT_PRESET),
    ]);
  });

  it('matches a file against the default preset when none is named', () => {
    expect([
      presetChecksFile(undefined, 'src/app.ts'),
      presetChecksFile(undefined, 'src/App.java'),
      presetChecksFile('cobol', 'src/app.ts'),
    ]).toEqual([true, false, false]);
  });

  it('refuses to fix a preset that has no language', () => {
    expect(() => languageFixer('cobol')).toThrow('no language fixes the cobol preset');
  });
});
