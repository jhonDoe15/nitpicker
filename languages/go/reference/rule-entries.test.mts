import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../shared/values/readers.mts';
import { buildReference } from '../../../core/reference/build.mts';
import { labelTable } from '../../../core/reference/labels/entry-labels.mts';
import { selectByLabels } from '../../../core/labels/analyzer-labels.mts';
import { GO_LINT_TOOLS } from '../catalog/go-config.mts';
import { ownRuleTable } from './own-rule-table.mts';
import { goRuleEntries, lintListing } from './rule-entries.mts';

const entries = goRuleEntries();
const ids = new Set(entries.map(({ id }) => id));
const reference = buildReference(process.cwd());
const goEntries = reference.filter((entry) => 'go' in Object(entry['analyzers']));

describe('the Go rules of the reference', () => {
  it('has an entry for every linter a Go finding can name', () => {
    const tools = new Set(entries.map(({ tool }) => tool));

    expect(GO_LINT_TOOLS.filter((tool) => !tools.has(tool))).toEqual([]);
  });

  it('names the rules the way findings print them', () => {
    const named = [
      'errcheck/unchecked',
      'go-rules/panic-for-failure',
      'vet/printf',
      'go-rules/unused-option',
    ];

    expect(named.map((id) => ids.has(id))).toEqual([true, true, true, false]);
  });

  it('takes the allowed form of every own rule from the guide', () => {
    const rows = ownRuleTable();
    const own = Object.keys(lintListing()['go-rules'] ?? {});

    expect(own.filter((rule) => !rows.get(rule)?.allowed)).toEqual([]);
  });

  it('gives every Go rule labels from the Go tables', () => {
    const table = labelTable();

    expect(entries.map(({ id }) => id).filter((id) => !table.has(id))).toEqual([]);
    expect([...(table.get('go-rules/unindexed-foreign-key') ?? [])]).toEqual([
      'performance',
      'persistence',
    ]);
  });

  it('gives every Go rule a summary, a reason and no format rule without its fix', () => {
    const bare = entries.filter(({ summary, why }) => !(/\w{3}/u.test(summary) && why));
    const formats = goEntries.filter(({ rule }) => rule === 'format');

    expect(bare.map(({ id }) => id)).toEqual([]);
    expect(formats.map(({ fix }) => fieldOf(fix, 'go'))).toEqual([
      'automatic',
      'automatic',
      'automatic',
    ]);
  });

  it('has an entry for the manifest findings of go.mod', () => {
    const manifest = goEntries.filter(({ tool }) => tool === 'dependencies');

    expect(
      manifest
        .map(({ id }) => id)
        .toSorted((left, right) => String(left).localeCompare(String(right))),
    ).toEqual(['dependencies/unlisted-dependency', 'dependencies/unused-dependency']);
  });

  it('marks the broad rules', () => {
    const broad = entries.filter(({ tier }) => tier === 'broad').map(({ id }) => id);

    expect(broad.toSorted((left, right) => left.localeCompare(right))).toEqual([
      'exhaustive/exhaustive',
      'go-rules/repeated-string-literal',
    ]);
  });

  it('keeps the Go analyzer for a label it can report and skips it for one it cannot', () => {
    const analyzers = [{ name: 'go', createInvocation: () => ({ command: 'go', args: [] }) }];
    const kept = (label: string) =>
      selectByLabels(analyzers, {
        labelNames: [label],
        analyzerNames: [],
        preset: 'go',
        entries: goEntries,
      }).analyzers.map(({ name }) => name);

    expect(kept('maintainability')).toEqual(['go']);
    expect(kept('security')).toEqual(['go']);
    expect(kept('react')).toEqual([]);
  });
});

describe('a preset guide that says little', () => {
  it('lists no rule without the section of own rules', () => {
    expect(ownRuleTable('# Go preset')).toEqual(new Map());
  });

  it('leaves the allowed form empty in a row of one cell', () => {
    expect(ownRuleTable('## Own rules\n| `one` | reports it |\n## Next\n')).toEqual(
      new Map([['one', { reports: 'reports it', allowed: '' }]]),
    );
  });
});
