import { mkdtempSync, rmSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { applyGeneratedBlock } from './checks-catalog.mts';
import { guideLink, headingAnchors } from './guide-pages.mts';
import { guideCell, optionalGuideCell } from './guide-tables.mts';
import { adviceOf } from './messages.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-guide-'));
const guide = path.join(root, 'guide.md');
const page = path.join(root, 'guide', 'page.md');

beforeAll(() => {
  mkdirSync(path.join(root, 'guide'));
  writeFileSync(
    guide,
    '# Guide\n\n| Id | Why |\n| --- | --- |\n| `a` | because |\n| `c` | [here](#guide), [there](other.md#x) |',
  );
  writeFileSync(page, '# Page\n\n## Section\n');
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('guide tables', () => {
  it('reads a table that ends with the file', () => {
    expect(optionalGuideCell(guide, 'a', 'why')).toBe('because');
  });

  it('makes the links of a cell relative to the repository', () => {
    expect(optionalGuideCell(guide, 'c', 'why')).toBe(
      `[here](${guide}#guide), [there](${path.join(root, 'other.md')}#x)`,
    );
  });

  it('names the guide, id and column of a missing cell', () => {
    expect(() => guideCell(guide, 'b', 'why')).toThrow(
      new Error(`${guide} has no table row for b with a "why" column`),
    );
  });
});

describe('guide links', () => {
  it('numbers repeated headings and ignores fenced ones', () => {
    expect(headingAnchors('# A\n```\n# B\n```\n## A\n')).toEqual(['a', 'a-1']);
  });

  it.each([
    ['page', { path: page }],
    ['section', { path: page, anchor: 'section' }],
    ['guide', { path: guide, anchor: 'guide' }],
    ['nowhere', { path: guide, anchor: 'nowhere' }],
  ])('links the anchor %s to the page that holds it', (anchor, expected) => {
    expect(guideLink(guide, anchor)).toEqual(expected);
  });
});

describe('generated spec blocks', () => {
  const start = '<!-- generated:custom-rules begin (npm run gen:checks) -->';
  const end = '<!-- generated:custom-rules end -->';

  it.each(['', start, end, `${end}\n${start}`])('refuses the markers %j', (text) => {
    expect(() => applyGeneratedBlock(text)).toThrow(
      new Error(`spec/checks.md must contain the markers ${start} and ${end}`),
    );
  });
});

describe('adviceOf', () => {
  const route = (entry: string): string =>
    `Do that. If this is intended, add ${entry} to "exceptions" in nitpicker.config.json.`;

  it('drops the exception sentence of a message', () => {
    expect(adviceOf(route('{"rule":"r","packages":["p"]}'))).toBe('Do that.');
  });

  it('refuses an exception entry that is not JSON', () => {
    expect(() => adviceOf(route('{rule}'))).toThrow(
      new Error('The exception route of a finding message is not valid JSON'),
    );
  });
});
