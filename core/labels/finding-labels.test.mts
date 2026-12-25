import { describe, expect, it } from 'vitest';
import { fallbackLabels, findingLabeler, labelCounts, perRule } from './finding-labels.mts';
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
    const labelsOf = findingLabeler({ areaOf });

    expect(labelsOf({ tool: 'go-rules', rule: 'io-in-loop' })).toEqual(['performance']);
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

describe('labelCounts', () => {
  it('counts the labels of findings in taxonomy order', () => {
    const counts = labelCounts([
      { labels: ['style'] },
      { labels: ['bug', 'async'] },
      { labels: ['bug'] },
      {},
    ]);

    expect(Object.entries(counts)).toEqual([
      ['bug', 2],
      ['style', 1],
      ['async', 1],
    ]);
  });
});

describe('perRule', () => {
  it('computes once per tool and rule, a missing one being empty', () => {
    const computed: string[] = [];
    const named = perRule((tool, rule) => {
      computed.push(`${tool}/${rule}`);
      return computed.length;
    });

    expect([named({}), named({ tool: '', rule: '' }), named({ tool: 't' })]).toEqual([1, 1, 2]);
    expect(computed).toEqual(['/', 't/']);
  });
});
