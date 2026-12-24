import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { buildReference } from './build.mts';
import {
  formattedText,
  referenceDataFiles,
  referenceFiles,
  staleReferenceFiles,
} from './generate.mts';
import { defineRecipes as untypedDefineRecipes } from '../fix/engine/recipes.mts';
import { DEFAULT_FIX_SOURCES, EVERY_RECIPE as UNTYPED_RECIPES } from '../fix/status/fix-status.mts';
import { PAGES as UNTYPED_PAGES } from '../../shared/reference/pages.mts';

const ALL_RECIPES: readonly unknown[] = UNTYPED_RECIPES;
const PAGES: readonly { id: string }[] = UNTYPED_PAGES;
const defineRecipes: (recipes: readonly unknown[]) => (typeof DEFAULT_FIX_SOURCES)['recipes'] =
  untypedDefineRecipes;

const REPOSITORY_ROOT = path.resolve(import.meta.dirname, '../..');
const PAGE_LIMIT = 512 * 1024;

const { temporaryRoot } = useGitFixtures();

function project(files: Record<string, string>) {
  const root = temporaryRoot('nitpicker-reference-');
  writeFiles(root, files);
  return root;
}

describe('the generated rule reference from the whole repository', () => {
  it('is up to date, and each page stays under the 512 KB GitHub renders: the local data files equal what the catalogs generate', () => {
    const generated = referenceFiles(REPOSITORY_ROOT);
    const data = new Map([...generated].filter(([file]) => file.endsWith('.json')));

    expect([...generated.keys()].toSorted()).toEqual(
      [
        ...PAGES.map(({ id }) => `shared/reference/rules/${id}.json`),
        ...PAGES.map(({ id }) => `docs/rules/${id}.md`),
        'docs/rules/README.md',
      ].toSorted(),
    );
    expect(staleReferenceFiles(REPOSITORY_ROOT, data)).toEqual([]);
    expect(
      [...generated]
        .filter(([file, text]) => file.endsWith('.md') && Buffer.byteLength(text) >= PAGE_LIMIT)
        .map(([file]) => file),
    ).toEqual([]);
  });

  it('builds the data files on their own, the same as the full run, and keeps them out of git so two rule changes never merge into one', () => {
    const generated = referenceFiles(REPOSITORY_ROOT);
    const data = referenceDataFiles(REPOSITORY_ROOT);

    expect([...data.keys()].toSorted()).toEqual(
      PAGES.map(({ id }) => `shared/reference/rules/${id}.json`).toSorted(),
    );
    expect([...data].filter(([file, text]) => generated.get(file) !== text)).toEqual([]);
    expect(
      readFileSync(path.join(REPOSITORY_ROOT, '.gitignore'), 'utf8')
        .split('\n')
        .filter((line) => line.startsWith('shared/reference/')),
    ).toEqual(['shared/reference/rules/']);
  });
});

describe('the fix status of the reference', () => {
  const recipe = {
    id: 'demo-tab-character',
    rules: [{ tool: 'checkstyle', rule: 'FileTabCharacter' }],
    presets: ['java'],
    scope: 'file',
    safety: 'safe',
    plan: () => ({ fixes: [], notes: [] }),
  };

  it('makes the stale check fail when a recipe is added without regenerating', () => {
    const files = referenceDataFiles(REPOSITORY_ROOT);
    const committed = project(
      Object.fromEntries([...files].map(([file, text]) => [file, `${text}\n`])),
    );
    const sources = {
      ...DEFAULT_FIX_SOURCES,
      recipes: defineRecipes([...ALL_RECIPES, recipe]),
    };

    expect(staleReferenceFiles(committed, files)).toEqual([]);
    expect(staleReferenceFiles(committed, referenceDataFiles(REPOSITORY_ROOT, sources))).toEqual([
      'shared/reference/rules/java-checkstyle.json',
    ]);
  });
});

describe('the generated pages', () => {
  it.each(['docs/rules/README.md', 'docs/rules/python-nitpicker.md'])(
    'are already in the form Prettier gives %s',
    async (file) => {
      const text = referenceFiles(REPOSITORY_ROOT).get(file) ?? '';

      expect(await formattedText(REPOSITORY_ROOT, file, text)).toBe(text);
    },
  );
});

describe('the reference of a repository without the linked guides', () => {
  it('is refused with each broken link', () => {
    expect(() => buildReference(temporaryRoot('nitpicker-reference-'))).toThrow(
      'The rule reference has problems:',
    );
  });
});
