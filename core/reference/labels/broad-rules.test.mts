import { describe, expect, it } from 'vitest';
import { referenceLinks } from '../../../shared/reference/store.mts';
import { broadRuleIds } from './entry-labels.mts';
import { isBroadGoRule } from '../../../languages/go/catalog/go-broad-rules.mts';
import { fieldOf, listOf, textOf, textsOf } from '../../../shared/values/readers.mts';

type Entry = { readonly id: string; readonly labels: readonly string[]; readonly tier: string };

const links: () => { index(): unknown } = referenceLinks;

function entriesOf(): Entry[] {
  return listOf(fieldOf(links().index(), 'entries')).map((entry) => ({
    id: textOf(fieldOf(entry, 'id')),
    labels: textsOf(fieldOf(entry, 'labels')),
    tier: textOf(fieldOf(entry, 'tier') ?? ''),
  }));
}

describe('the broad rule table', () => {
  const entries = new Map(entriesOf().map((entry) => [entry.id, entry]));

  it('names only rules the reference has, and marks each one broad', () => {
    const ids = [...broadRuleIds()];
    expect(ids.filter((id) => !entries.has(id))).toEqual([]);
    expect(ids.filter((id) => entries.get(id)?.tier !== 'broad')).toEqual([]);
  });

  it('leaves style rules out, since style is listed last anyway', () => {
    expect([...broadRuleIds()].filter((id) => entries.get(id)?.labels[0] === 'style')).toEqual([]);
  });

  it('marks no other entry broad', () => {
    const broad = broadRuleIds();
    const marked = [...entries.values()].filter(({ id, tier }) => {
      const [tool = '', rule = ''] = id.split('/');
      return tier === 'broad' && !broad.has(id) && !isBroadGoRule(tool, rule);
    });
    expect(marked).toEqual([]);
  });
});
