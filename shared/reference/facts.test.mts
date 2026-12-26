import { describe, expect, it } from 'vitest';
import { docsRootUrl, docsUrl } from '../messages/docs-url.mts';
import { exceptionSnippet, ruleEntry } from './entry.mts';
import { FIX_STATUS, fixStatusIn, fixText } from './fix-status.mts';
import type { EntryFields, RuleEntry } from './typed/entry-types.mts';
import {
  allowedText,
  analyzersText,
  entryFacts,
  entryLinks,
  linkUrl,
  plainText,
  presetsOf,
  printedTools,
} from './facts.mts';

const BASE = {
  tool: 'structure',
  rule: 'function-lines-limit',
  page: 'checks',
  summary: 'A function is too long.',
  why: 'Long functions hide bugs.',
  allowed: 'Split it.',
  limit: 'more than 50 lines',
  analyzers: { typescript: ['structure'], javascript: ['structure'], java: ['java'] },
  exception: { key: 'exceptions', rule: 'structure/function-lines-limit', function: true },
};
const entry = (fields: Partial<EntryFields> = {}): RuleEntry => ruleEntry({ ...BASE, ...fields });
const labels = (facts: readonly { readonly label: string }[]): string[] =>
  facts.map(({ label }) => label);

describe('printedTools', () => {
  it('lists the entry tool and the tools its findings print, without the family tool eslint', () => {
    expect(printedTools(entry({ findingTools: ['crap'] }))).toEqual(['structure', 'crap']);
    expect(printedTools(entry({ tool: 'eslint', findingTools: ['eslint-lint'] }))).toEqual([
      'eslint-lint',
    ]);
  });
});

describe('presetsOf and analyzersText', () => {
  it('lists presets in preset order', () => {
    expect(presetsOf(entry())).toEqual(['typescript', 'javascript', 'java']);
  });

  it('names the analyzers once when every preset shares them, and by preset otherwise', () => {
    expect(
      analyzersText(entry({ analyzers: { typescript: ['structure'], java: ['structure'] } })),
    ).toBe('`structure`');
    expect(analyzersText(entry())).toBe('`structure` (TypeScript and JavaScript); `java` (Java)');
  });

  it('names nothing for a finding no analyzer runs', () => {
    expect(analyzersText(entry({ analyzers: { typescript: [], java: [] } }))).toBeUndefined();
  });
});

describe('entryFacts', () => {
  it('lists the facts in reading order, skipping those the entry lacks', () => {
    const facts = entryFacts(entry());

    expect(labels(facts)).toEqual([
      'Presets',
      'Analyzers',
      'Why it is on',
      'Allowed form',
      'Threshold',
      'Exception',
    ]);
    expect(facts.find(({ label }) => label === 'Presets')?.text).toBe(
      'TypeScript, JavaScript and Java',
    );
    expect(facts.find(({ label }) => label === 'Exception')?.text).toBe(
      'If this is intended, add `{"rule":"structure/function-lines-limit","paths":["<path>"],"function":"<function>","reason":"..."}` to "exceptions" in nitpicker.config.json.',
    );
  });

  it('adds what the entry names beyond the common facts', () => {
    const facts = entryFacts(
      entry({
        findingTools: ['crap'],
        samples: ['structure/function-lines-limit'],
        builds: { java: ['gradle', 'maven'] },
        scope: 'Main sources.',
        versions: '`orm` `<1.0.0`: a find joins.',
        allowedIn: { java: 'Split it into methods.' },
        example: { code: 'run();', language: 'java' },
        forms: [
          { label: 'a', message: 'Use one.' },
          { label: 'b', message: 'Use one.' },
          { message: 'Use two.' },
        ],
      }),
    );

    expect(labels(facts)).toEqual([
      'Printed as',
      'For example',
      'Presets',
      'Analyzers',
      'Builds',
      'Scope',
      'Library versions',
      'Why it is on',
      'Allowed form',
      'Allowed form in Java',
      'Example of the allowed form',
      'Threshold',
      'Exception',
      'Allowed forms by message',
    ]);
    expect(facts.find(({ label }) => label === 'Printed as')?.text).toBe(
      '`structure/function-lines-limit` and `crap/function-lines-limit`',
    );
    expect(facts.find(({ label }) => label === 'Builds')?.text).toBe('Gradle and Maven');
    expect(facts.find(({ label }) => label === 'Example of the allowed form')).toEqual({
      label: 'Example of the allowed form',
      code: 'run();',
      language: 'java',
    });
    expect(facts.at(-1)).toEqual({
      label: 'Allowed forms by message',
      items: ['`a`, `b`: Use one.', 'Use two.'],
    });
  });

  it('names the builds of each preset when they differ', () => {
    const facts = entryFacts(
      entry({
        analyzers: { java: ['java'], kotlin: ['kotlin'] },
        builds: { java: ['gradle', 'maven'], kotlin: ['gradle'] },
      }),
    );

    expect(facts.find(({ label }) => label === 'Builds')?.text).toBe(
      'Gradle and Maven (Java); Gradle (Kotlin)',
    );
  });
});

describe('allowedText', () => {
  it("points at the tool's documentation, then at the guide, when the entry has no allowed form", () => {
    const link = { label: 'Rule page', url: 'https://example.com/rule' };
    const guide = { label: 'Guide', path: 'docs/usage.md', anchor: 'rules' };

    expect(allowedText(entry())).toBe('Split it.');
    expect(allowedText(entry({ allowed: undefined, links: [link], docs: [guide] }))).toBe(
      "See the tool's documentation: [Rule page](https://example.com/rule).",
    );
    expect(allowedText(entry({ allowed: undefined, docs: [guide] }))).toBe(
      'See the guide: [Guide](docs/usage.md#rules).',
    );
    expect(allowedText(entry({ allowed: undefined }))).toBeUndefined();
  });
});

describe('plainText', () => {
  it('drops code-span backticks and writes links as their label and URL', () => {
    const root = 'https://github.com/example/nitpicker/blob/v1.0.0';

    expect(
      plainText(
        'Use `run()`; see [Guide](docs/usage.md#rules) and [Rule](https://example.com/rule).',
        root,
      ),
    ).toBe(
      `Use run(); see Guide (${root}/docs/usage.md#rules) and Rule (https://example.com/rule).`,
    );
  });
});

describe('entryLinks and linkUrl', () => {
  it('lists the guides of the repository first, then outside documentation', () => {
    const outside = { label: 'Rule documentation', url: 'https://example.com/rule', extra: 1 };
    const links = entryLinks(
      entry({
        docs: [{ label: 'Checks catalog', path: 'spec/checks.md', anchor: 'structure' }],
        links: [outside],
      }),
    );

    expect(links.map(({ label }) => label)).toEqual(['Checks catalog', 'Rule documentation']);
    const [guide = {}, documentation = {}] = links;

    expect(linkUrl(guide, docsRootUrl())).toBe(docsUrl('spec/checks.md', 'structure'));
    expect(linkUrl(documentation)).toBe('https://example.com/rule');
    expect(linkUrl(guide)).toBeUndefined();
  });
});

describe('text without a published target', () => {
  it('names a build it has no title for by its id', () => {
    const facts = entryFacts(
      ruleEntry({ ...BASE, analyzers: { java: ['pmd'] }, builds: { java: ['ant'] } }),
    );

    expect(facts.filter(({ label }) => label === 'Builds')).toEqual([
      { label: 'Builds', text: 'ant' },
    ]);
  });

  it('keeps only the label of a relative link when there is no docs root', () => {
    expect(plainText('See [the guide](docs/a.md#b).', undefined)).toBe('See the guide.');
  });

  it('prefers a url and has none for a target without a path', () => {
    expect(linkUrl({ url: 'https://example.com/x', path: 'a.md' })).toBe('https://example.com/x');
    expect(linkUrl({}, docsRootUrl())).toBeUndefined();
  });

  it('reads a preset without a fix as none and prints an unknown status as it is', () => {
    expect(fixStatusIn({}, 'java')).toBe(FIX_STATUS.none);
    expect(fixText({ id: 'a/b', fix: { java: 'later' } }, ['java'])).toBe('later');
    expect(fixText({ id: 'a/b', fix: { java: 'later' } }, ['java', 'go'])).toBe(
      'Later in Java, none in Go.',
    );
  });

  it('writes an exception entry without a rule with an empty one', () => {
    expect(exceptionSnippet({ key: 'exceptions' })).toBe(
      exceptionSnippet({ key: 'exceptions', rule: '' }),
    );
  });
});
