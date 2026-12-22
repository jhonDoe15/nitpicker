import { globSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { fallbackLabels, findingLabeler, labelCounts, withLabels } from './finding-labels.mts';
import {
  GOCRITIC_CHECKERS,
  GO_RULE_NAMES,
  goLabels,
} from '../../languages/go/catalog/go-labels.mts';
import { LABELS } from './taxonomy.mts';
import { ruleEntry } from '../../shared/reference/entry.mts';
import { indexEntries } from '../../shared/reference/store.mts';
import { areaOf } from '../diff/reporting/format/rule-groups/finding-areas.mts';

const index = indexEntries([
  ruleEntry({
    tool: 'pmd',
    rule: 'UnorderedQuery',
    summary: 'x',
    analyzers: {},
    exception: {},
    labels: ['bug', 'persistence'],
  }),
]);

describe('findingLabeler', () => {
  it('reads the labels of the reference entry', () => {
    const labelsOf = findingLabeler({ areaOf });

    expect(labelsOf({ tool: 'pmd', rule: 'UnorderedQuery' })).toEqual(['bug', 'persistence']);
    expect(labelsOf({ tool: 'eslint-lint', rule: '@typescript-eslint/await-thenable' })).toEqual([
      'bug',
      'async',
    ]);
  });

  it('keeps the labels a finding brings, as the rules a project writes do', () => {
    const labelsOf = findingLabeler({ areaOf, index: () => index });

    expect(labelsOf({ tool: 'custom-rules', rule: 'custom/x', labels: ['security'] })).toEqual([
      'security',
    ]);
    expect(labelsOf({ tool: 'pmd', rule: 'UnorderedQuery', labels: ['security'] })).toEqual([
      'bug',
      'persistence',
    ]);
  });

  it('labels Go findings from its own table', () => {
    const labelsOf = findingLabeler({ areaOf, index: () => index });

    expect(labelsOf({ tool: 'go-rules', rule: 'io_in_loop' })).toEqual(['performance']);
  });

  it('falls back to the area of a finding the reference does not know', () => {
    const labelsOf = findingLabeler({ areaOf, index: () => index });

    expect(labelsOf({ tool: 'prettier-format', rule: 'format' })).toEqual(['style']);
    expect(labelsOf({ tool: 'coverage', rule: 'nothing-known' })).toEqual(['tests']);
    expect(labelsOf({ tool: 'some-tool', rule: 'x' })).toEqual(['maintainability']);
  });

  it('reads the index once per tool and rule', () => {
    let reads = 0;
    const labelsOf = findingLabeler({
      areaOf,
      index: () => {
        reads += 1;
        return index;
      },
    });

    labelsOf({ tool: 'some-tool', rule: 'x' });
    labelsOf({ tool: 'some-tool', rule: 'x' });

    expect(reads).toBe(1);
  });
});

describe('fallbackLabels', () => {
  it('labels type errors as bugs', () => {
    expect(fallbackLabels('types')).toEqual(['bug']);
  });
});

describe('withLabels and labelCounts', () => {
  it('copies each finding with its labels and counts them in taxonomy order', () => {
    const input: { tool: string; rule: string; labels?: readonly string[] }[] = [
      { tool: 'a', rule: 'x' },
      { tool: 'b', rule: 'y' },
    ];
    const findings = withLabels(input, ({ tool }) => (tool === 'a' ? ['style'] : ['bug', 'async']));

    expect(findings[1]).toEqual({ tool: 'b', rule: 'y', labels: ['bug', 'async'] });
    expect(labelCounts([...findings, { labels: ['bug'] }])).toEqual({ bug: 2, style: 1, async: 1 });
    expect(Object.keys(labelCounts([...findings, { labels: ['bug'] }]))).toEqual([
      'bug',
      'style',
      'async',
    ]);
  });
});

describe('goLabels', () => {
  it.each([
    ['staticcheck', 'SA1019', ['bug']],
    ['staticcheck', 'ST1003', ['style']],
    ['staticcheck', 'QF1001', ['simplification']],
    ['staticcheck', 'S1000', ['simplification']],
    ['gocritic', 'sqlQuery', ['bug', 'persistence']],
    ['gocritic', 'unlisted', ['simplification']],
    ['go-rules', 'unindexed_foreign_key', ['performance', 'persistence']],
    ['go-rules', 'unlisted', ['maintainability']],
    ['gosec', 'G101', ['security']],
  ])('labels %s/%s', (tool, rule, labels) => {
    expect(goLabels(tool, rule)).toEqual(labels);
  });

  it('leaves other tools to the reference', () => {
    expect(goLabels('eslint-lint', 'no-var')).toBeUndefined();
  });

  it('uses only labels of the taxonomy, kinds first', () => {
    const all = [
      ...GO_RULE_NAMES.map((rule) => goLabels('go-rules', rule)),
      ...GOCRITIC_CHECKERS.map((rule) => goLabels('gocritic', rule)),
    ];

    expect(all.flat().filter((label) => label === undefined || !LABELS.includes(label))).toEqual(
      [],
    );
  });

  it('labels every analyzer of the Go rules', () => {
    const analyzerName = /^\s+Name:\s+"([a-z0-9_]+)",$/gmu;
    const names = globSync('languages/go/lint/rules/*/*.go').flatMap((file) =>
      [...readFileSync(file, 'utf8').matchAll(analyzerName)].flatMap((match) => match[1] ?? []),
    );

    expect(names.length).toBeGreaterThan(40);
    expect(names.filter((name) => !GO_RULE_NAMES.includes(name))).toEqual([]);
  });
});
