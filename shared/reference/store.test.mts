import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { docsRootUrl, docsUrl } from '../messages/docs-url.mts';
import { ruleEntry } from './entry.mts';
import { isEncodedPage } from './typed/entry-fields.mts';
import type { EncodedPage, EntryFields, HelpedFinding, RuleEntry } from './typed/entry-types.mts';
import {
  buildMissingDataInCheckout,
  closestIds,
  readPageData,
  entryForFinding,
  helpUriFor,
  indexEntries,
  lookupEntries,
  decodePage,
  encodePage,
  readReferenceEntries,
  referenceLinks,
  referenceUrl,
  withHelpUris,
} from './store.mts';

function entryOf(fields: Pick<EntryFields, 'tool' | 'rule'> & Partial<EntryFields>): RuleEntry {
  return ruleEntry({ summary: 'Summary.', analyzers: {}, exception: {}, ...fields });
}

const pmdEntry = entryOf({ tool: 'pmd', rule: 'UnusedLocalVariable', page: 'java-pmd' });
const entries = [
  pmdEntry,
  entryOf({
    tool: 'eslint',
    rule: '@typescript-eslint/no-explicit-any',
    page: 'typescript-eslint',
    findingTools: ['eslint-lint'],
  }),
  entryOf({
    tool: 'mypy',
    rule: '<error code>',
    page: 'python-types',
    pattern: '^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$',
  }),
  entryOf({
    tool: 'ruff',
    rule: 'F401',
    page: 'python-ruff',
  }),
];
const index = indexEntries(entries);

function roundTrip(page: EncodedPage): EncodedPage {
  const parsed: unknown = JSON.parse(JSON.stringify(page));
  if (!isEncodedPage(parsed)) {
    throw new Error('The encoded page did not survive JSON');
  }
  return parsed;
}

describe('entryForFinding', () => {
  it('finds the entry of the tool and rule a finding prints', () => {
    expect(entryForFinding(index, { tool: 'pmd', rule: 'UnusedLocalVariable' })?.id).toBe(
      'pmd/UnusedLocalVariable',
    );
    expect(
      entryForFinding(index, { tool: 'eslint-lint', rule: '@typescript-eslint/no-explicit-any' })
        ?.id,
    ).toBe('eslint/@typescript-eslint/no-explicit-any');
  });

  it('finds the entry that stands for every rule matching its pattern', () => {
    expect(entryForFinding(index, { tool: 'mypy', rule: 'attr-defined' })?.id).toBe(
      'mypy/<error code>',
    );
    expect(entryForFinding(index, { tool: 'pmd', rule: 'attr-defined' })).toBeUndefined();
  });

  it('finds nothing for a rule the reference does not know', () => {
    expect(entryForFinding(index, { tool: 'pmd', rule: 'Nope' })).toBeUndefined();
  });
});

describe('lookupEntries', () => {
  it('finds a rule by its id, in any case, and by the tool name a finding prints', () => {
    expect(lookupEntries(index, 'pmd/UnusedLocalVariable').map(({ id }) => id)).toEqual([
      'pmd/UnusedLocalVariable',
    ]);
    expect(lookupEntries(index, ' PMD/unusedlocalvariable ').map(({ id }) => id)).toEqual([
      'pmd/UnusedLocalVariable',
    ]);
    expect(lookupEntries(index, 'eslint-lint/@typescript-eslint/no-explicit-any')).toHaveLength(1);
  });

  it('finds a bare rule name', () => {
    expect(lookupEntries(index, 'F401').map(({ id }) => id)).toEqual(['ruff/F401']);
  });

  it('finds the family a tool/rule name matches and nothing for an unknown name', () => {
    expect(lookupEntries(index, 'mypy/attr-defined').map(({ id }) => id)).toEqual([
      'mypy/<error code>',
    ]);
    expect(lookupEntries(index, 'mypy/Attr_Defined')).toEqual([]);
    expect(lookupEntries(index, 'nothing/here')).toEqual([]);
  });
});

describe('closestIds', () => {
  it('names the entries nearest to a misspelled rule, nearest first', () => {
    expect(closestIds(index, 'pmd/UnusedLocalVarable')[0]).toBe('pmd/UnusedLocalVariable');
    expect(closestIds(index, 'unusedlocal')).toEqual(['pmd/UnusedLocalVariable']);
  });

  it('names nothing when nothing is near and limits the list', () => {
    expect(closestIds(index, 'zzzzzzzzzzzzzzzzzzzzzzzz/qqqqqqqqqqqqqqqqqq')).toEqual([]);
    expect(closestIds(index, 'f', 1)).toHaveLength(1);
  });
});

describe('referenceUrl', () => {
  it('links the page of the entry at its anchor', () => {
    expect(referenceUrl(pmdEntry, docsRootUrl())).toBe(
      docsUrl('docs/rules/java-pmd.md', 'pmd-unusedlocalvariable'),
    );
  });
});

describe('the committed reference', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('reads every entry and indexes them', () => {
    const committed = readReferenceEntries();

    expect(committed.length).toBeGreaterThan(2000);
    expect(referenceLinks().index().entries).toHaveLength(committed.length);
  });

  it('gives a helpUri for a rule it knows and none for one it does not', () => {
    const links = referenceLinks();

    expect(helpUriFor(links, { tool: 'structure', rule: 'function-lines-limit' })).toBe(
      docsUrl('docs/rules/checks.md', 'structure-function-lines-limit'),
    );
    expect(helpUriFor(links, { tool: 'nothing', rule: 'here' })).toBeUndefined();
  });

  it('gives no helpUri when the package gives no link root', () => {
    const known = referenceLinks();
    const links = { index: () => known.index(), root: () => undefined };
    const finding = { tool: 'structure', rule: 'function-lines-limit' };
    const findings = [finding];

    expect(helpUriFor(links, finding)).toBeUndefined();
    expect(withHelpUris(findings, links)).toEqual(findings);
  });

  it('reads the data and the link root once per referenceLinks object', () => {
    const links = referenceLinks();

    expect(links.index()).toBe(links.index());
    expect(links.root()).toBe(links.root());
    expect(links.index()).not.toBe(referenceLinks().index());
  });

  it('reads the data once per process for findings that come without a reference', () => {
    const finding = { tool: 'structure', rule: 'function-lines-limit' };
    const reads = vi.spyOn(JSON, 'parse');
    const first = withHelpUris([finding]);
    reads.mockClear();

    expect(withHelpUris([finding])).toEqual(first);
    expect(reads).not.toHaveBeenCalled();
  });

  it('finds a dotted detekt rule by its last part', () => {
    expect(
      lookupEntries(referenceLinks().index(), 'MagicNumber')
        .map(({ id }) => id)
        .filter((id) => id.startsWith('detekt/')),
    ).toEqual(['detekt/detekt.style.MagicNumber']);
  });
});

describe('encodePage and decodePage', () => {
  it('keeps each value once and restores the entries with their derived fields', () => {
    const page = [
      entryOf({ tool: 'demo', rule: 'one', page: 'checks', why: 'Shared.', limit: '5' }),
      entryOf({ tool: 'demo', rule: 'two', page: 'checks', why: 'Shared.' }),
    ];
    const encoded = encodePage(page);

    expect(encoded.values.filter((value) => value === 'Shared.')).toHaveLength(1);
    expect(encoded.fields).toEqual([
      'tool',
      'rule',
      'summary',
      'analyzers',
      'exception',
      'why',
      'limit',
    ]);
    expect(decodePage('checks', roundTrip(encoded))).toEqual(page);
  });
});

describe('withHelpUris', () => {
  it('adds a helpUri to the findings whose rule is known and keeps one already given', () => {
    const known = { tool: 'structure', rule: 'function-lines-limit' };
    const given = { ...known, helpUri: 'https://example.com/rule' };
    const unknown = { tool: 'nothing', rule: 'here' };

    const inputs: HelpedFinding[] = [known, given, unknown];
    const results = withHelpUris(inputs);

    expect(results[0]).toEqual({
      ...known,
      helpUri: docsUrl('docs/rules/checks.md', 'structure-function-lines-limit'),
    });
    expect(results[1]?.helpUri).toBe('https://example.com/rule');
    expect(results[2]).toBe(unknown);
  });

  it('returns an empty list untouched', () => {
    const none: { tool: string; rule: string }[] = [];

    expect(withHelpUris(none)).toBe(none);
  });
});

describe('reference pages and links', () => {
  it('refuses a page holding an entry without its required fields', () => {
    const encoded = { fields: ['rule'], values: ['r'], entries: [[0]] };

    expect(() => decodePage('checks', encoded)).toThrow(
      new Error('The reference data of checks holds an entry without its required fields'),
    );
  });

  it('has no link for an entry that is on no page', () => {
    expect(referenceUrl({ anchor: 'tool-rule' }, docsRootUrl())).toBeUndefined();
  });
});

describe('the reference data of a checkout', () => {
  const missing = new URL('./no-such-folder/', import.meta.url);
  const generator = new URL(import.meta.url);
  const built = (status: number, stderr: string, error?: Error) => () => {
    buildMissingDataInCheckout({
      data: missing,
      generator,
      run: () => ({ status, stderr, error }),
    });
  };

  it('is built when pages are missing and the generator is there', () => {
    const runs: URL[] = [];
    buildMissingDataInCheckout({
      data: missing,
      generator,
      run: (script) => {
        runs.push(script);
        return { status: 0, stderr: '' };
      },
    });

    expect(runs).toEqual([generator]);
  });

  it.each([
    ['what the generator wrote', built(1, 'bad rule'), 'bad rule'],
    ['why it could not run', built(1, '', new Error('spawn failed')), 'spawn failed'],
  ])('fails with %s', (_case, build, reason) => {
    expect(build).toThrow(
      new Error(`Building the rule reference failed (npm run gen:rules -- --data): ${reason}`),
    );
  });

  it('refuses a data file that holds no encoded page', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-reference-'));
    writeFileSync(path.join(folder, 'broken.json'), '{}');
    const read = () => readPageData('broken', pathToFileURL(`${folder}/`));

    expect(read).toThrow(new Error('The reference data of broken is not an encoded page'));
    rmSync(folder, { recursive: true, force: true });
  });
});
