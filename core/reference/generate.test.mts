import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';
import { fieldAt, listOf } from '../../scripts/json/fields.mts';
import { textOf } from '../../shared/values/readers.mts';
import { writeFiles } from '../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { buildReference, entryProblems, withGuidePage } from './build.mts';
import type { ReferenceEntry } from './build.mts';
import { formattedText, referenceFiles, staleReferenceFiles } from './generate.mts';

import { PAGES as UNTYPED_PAGES } from '../../shared/reference/pages.mts';
import { anchorOf } from '../../shared/reference/entry.mts';

const PAGES: readonly { id: string }[] = UNTYPED_PAGES;

const REPOSITORY_ROOT = path.resolve(import.meta.dirname, '../..');
const RELEASE_WORKFLOW = '.github/workflows/github-release.yml';

const { temporaryRoot } = useGitFixtures();

function project(files: Record<string, string>) {
  const root = temporaryRoot('nitpicker-reference-');
  writeFiles(root, files);
  return root;
}

function entry(rule: string, fields: Record<string, unknown> = {}): ReferenceEntry {
  return {
    id: `demo/${rule}`,
    tool: 'demo',
    rule,
    anchor: anchorOf('demo', rule),
    page: PAGES[0]?.id,
    ...fields,
  };
}

describe('the generated rule reference', () => {
  it('keeps the pages out of git, since the release workflow commits them only on the release commit', () => {
    const workflow: unknown = parse(
      readFileSync(path.join(REPOSITORY_ROOT, RELEASE_WORKFLOW), 'utf8'),
    );
    const commitStep = listOf(fieldAt(workflow, 'jobs', 'release', 'steps')).find(
      (step) => fieldAt(step, 'id') === 'release-commit',
    );

    expect(
      readFileSync(path.join(REPOSITORY_ROOT, '.gitignore'), 'utf8')
        .split('\n')
        .filter((line) => line.startsWith('docs/')),
    ).toEqual(['docs/rules/']);
    expect(
      textOf(fieldAt(commitStep, 'run'))
        .split('\n')
        .filter((line) => /^(?:npm run gen:rules|git add)/u.test(line)),
    ).toEqual(['npm run gen:rules', 'git add --force docs/rules']);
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

describe('staleReferenceFiles', () => {
  it('lists the files that differ from the generated text or are missing', () => {
    const root = project({ 'a.md': 'same\n', 'b.md': 'old\n', 'd.json': '[\n  { "a": 1 }\n]\n' });
    const generated = new Map([
      ['a.md', 'same\n'],
      ['b.md', 'new\n'],
      ['c.md', 'new\n'],
      ['d.json', '[{"a":1}]'],
      ['e.json', '[]'],
    ]);

    expect(staleReferenceFiles(root, generated)).toEqual(['b.md', 'c.md', 'e.json']);
  });
});

describe('entryProblems', () => {
  it('accepts entries with distinct ids and anchors on known pages', () => {
    const root = project({});

    expect(entryProblems([entry('one'), entry('two')], root)).toEqual([]);
  });

  it('reports duplicate ids and anchors and unknown pages', () => {
    const root = project({});

    expect(
      entryProblems(
        [entry('one'), entry('one'), entry('two', { page: 'nowhere' }), entry('Three')],
        root,
      ),
    ).toEqual([
      'duplicate id demo/one',
      'duplicate anchor demo-one',
      'demo/two: unknown page nowhere',
    ]);
  });

  it('reports a guide link to a file or a heading that does not exist', () => {
    const root = project({ 'docs/guide.md': '# Guide\n\n## Error Prone and NullAway\n' });
    const link = (docsPath: string, anchor?: string) =>
      entry('one', { docs: [{ label: 'Guide', path: docsPath, anchor }] });

    expect(entryProblems([link('docs/guide.md', 'error-prone-and-nullaway')], root)).toEqual([]);
    expect(entryProblems([link('docs/guide.md')], root)).toEqual([]);
    expect(entryProblems([link('docs/guide.md', 'missing')], root)).toEqual([
      'demo/one: docs/guide.md has no heading #missing',
    ]);
    expect(entryProblems([link('docs/gone.md')], root)).toEqual([
      'demo/one: docs/gone.md does not exist',
    ]);
    expect(entryProblems([link('../gone.md')], root)).toEqual([
      'demo/one: ../gone.md is outside the repository',
    ]);
  });

  it('checks a link to a rule page against the entries, since the pages are not on disk', () => {
    const root = project({});
    const page = `docs/rules/${PAGES[0]?.id ?? ''}.md`;
    const link = (anchor?: string) =>
      entry('one', { docs: [{ label: 'Counterpart', path: page, anchor }] });

    expect(entryProblems([link('demo-one')], root)).toEqual([]);
    expect(entryProblems([link()], root)).toEqual([]);
    expect(entryProblems([link('demo-gone')], root)).toEqual([
      `demo/one: the reference has no ${page}#demo-gone`,
    ]);
  });
});

describe('the reference of a repository without the linked guides', () => {
  it('is refused with each broken link', () => {
    expect(() => buildReference(temporaryRoot('nitpicker-reference-'))).toThrow(
      'The rule reference has problems:',
    );
  });
});

describe('the guide link of a rule', () => {
  it('keeps a link that names no repository file, without its anchor', () => {
    const url = 'https://example.org/rule';

    expect(withGuidePage({ label: 'docs', anchor: 'a', url })).toEqual({ label: 'docs', url });
  });
});
