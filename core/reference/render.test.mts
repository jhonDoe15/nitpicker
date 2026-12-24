import { describe, expect, it } from 'vitest';
import { PAGES as UNTYPED_PAGES } from '../../shared/reference/pages.mts';
import { renderReference } from './render.mts';

const PAGES: readonly { readonly id: string; readonly summary: string; readonly guide: string }[] =
  UNTYPED_PAGES;
const [PAGE, OTHER] = PAGES;
const NOTES = { credits: {}, exceptions: {} };

function entry(rule: string, fields: Readonly<Record<string, unknown>> = {}) {
  return {
    id: `demo/${rule}`,
    tool: 'demo',
    rule,
    page: PAGE?.id,
    summary: `do not ${rule}`,
    analyzers: {},
    exception: {},
    ...fields,
  };
}

function pageOf(entries: readonly ReturnType<typeof entry>[], id = PAGE?.id): string {
  return renderReference(entries, NOTES).get(`docs/rules/${String(id)}.md`) ?? '';
}

function linesStarting(text: string, start: string): string[] {
  return text.split('\n').filter((line) => line.startsWith(start));
}

describe('renderReference', () => {
  it('escapes prose but not code, and points a link from the folder of the page', () => {
    const page = pageOf([
      entry('a', {
        why: 'a*b and `c*d`, see [the _guide_](docs/mindset.md#top) or [web](https://x.dev/a_b)',
      }),
    ]);

    expect(linesStarting(page, '- **Why it is on:**')).toEqual([
      '- **Why it is on:** a\\*b and `c*d`, see [the \\_guide\\_](../mindset.md#top) or [web](https://x.dev/a_b)',
    ]);
  });

  it('links the docs of a rule, leaving out the guide of its page', () => {
    const [guide = '', anchor] = (PAGE?.guide ?? '').split('#');
    const page = pageOf([
      entry('a', {
        docs: [
          { label: 'Guide', path: guide, anchor },
          { label: 'Plain', path: 'docs/mindset.md' },
        ],
        links: [{ label: 'Tool', url: 'https://x.dev' }],
      }),
    ]);

    expect(linesStarting(page, '- **See also:**')).toEqual([
      '- **See also:** [Plain](../mindset.md), [Tool](https://x.dev)',
    ]);
  });

  it('counts one rule in the singular and lists a shared fact once for five or more', () => {
    const shared = ['a', 'b', 'c', 'd', 'e'].map((rule) => entry(rule, { why: 'Same reason.' }));

    expect(linesStarting(pageOf([entry('a')]), String(PAGE?.summary))).toEqual([
      `${String(PAGE?.summary)} This page lists 1 rule. [All pages](README.md).`,
    ]);
    expect(linesStarting(pageOf(shared), '- **Why it is on:**')).toEqual([
      '- **Why it is on:** Same reason.',
    ]);
    expect(linesStarting(pageOf(shared.slice(1)), '- **Why it is on:**')).toHaveLength(4);
  });

  it('gives a page without rules its file and a zero in the index', () => {
    const pages = renderReference([entry('a')], NOTES);

    expect(pages.size).toBe(PAGES.length + 1);
    expect(linesStarting(pageOf([entry('a')], OTHER?.id), '### ')).toEqual([]);
    expect(
      linesStarting(pages.get('docs/rules/README.md') ?? '', '| [').map(
        (line) => line.split('|')[2]?.trim() ?? '',
      ),
    ).toEqual(PAGES.map(({ id }) => (id === PAGE?.id ? '1' : '0')));
  });

  it('refuses an entry that lacks its required fields', () => {
    expect(() => renderReference([{ id: 'demo/x' }], NOTES)).toThrow(
      'The reference entry demo/x lacks its required fields',
    );
  });
});
