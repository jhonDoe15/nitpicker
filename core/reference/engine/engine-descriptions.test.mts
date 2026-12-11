import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  descriptionSourcesOf,
  ENGINE_DESCRIPTION_TABLES,
  readDescriptionSources,
  refreshedTable,
  spotbugsTitle,
  tableFile,
} from './engine-descriptions.mts';

describe('engine rule descriptions', () => {
  const sources = readDescriptionSources();

  it.each(ENGINE_DESCRIPTION_TABLES)(
    'the %s table matches the rule reference (refresh with write-engine-descriptions.mts)',
    (table) => {
      const text = readFileSync(tableFile(table), 'utf8');
      expect(refreshedTable(table, text, sources)).toBe(text);
    },
  );

  it('turns a SpotBugs documentation anchor into a title', () => {
    expect(
      spotbugsTitle(
        'CN_IMPLEMENTS_CLONE_BUT_NOT_CLONEABLE',
        'cn-class-defines-clone-but-doesn-t-implement-cloneable-cn-implements-clone-but-not-cloneable',
      ),
    ).toBe("Class defines clone but doesn't implement cloneable");
    expect(
      spotbugsTitle(
        'SA_FIELD_SELF_COMPUTATION',
        'sa-nonsensical-self-computation-involving-a-field-e-g-x-x-sa-field-self-computation',
      ),
    ).toBe('Nonsensical self computation involving a field');
    expect(spotbugsTitle('DMI_DOH', 'dmi-d-oh-a-nonsensical-method-invocation-dmi-doh')).toBe(
      "D'oh: a nonsensical method invocation",
    );
  });

  it('refuses a source the reference does not have', () => {
    expect(() => refreshedTable('java', 'Rule\tpmd/NoSuchRule\t-\n', sources)).toThrow(
      'the rule reference has no entry pmd/NoSuchRule',
    );
  });

  it('keeps only reference summaries, SpotBugs anchors and own texts of the expected shape', () => {
    const built = descriptionSourcesOf({
      entries: [
        { id: 'pmd/Kept', summary: 'Kept summary.' },
        { id: 'pmd/NoSummary', summary: 3 },
      ],
      spotbugs: {
        rules: { XX_KEPT: { anchor: 'xx-kept-title' }, XX_BARE: {}, XX_EMPTY: { anchor: '' } },
      },
      own: { java: { Rule: 3 } },
    });

    expect(built).toEqual({
      summaries: new Map([['pmd/Kept', 'Kept summary.']]),
      spotbugsAnchors: new Map([['XX_KEPT', 'xx-kept-title']]),
      own: {},
    });
    expect(descriptionSourcesOf({ entries: [], spotbugs: { rules: 'none' }, own: 'none' })).toEqual(
      {
        summaries: new Map(),
        spotbugsAnchors: new Map(),
        own: {},
      },
    );
  });

  it('describes rules from own texts, SpotBugs anchors and reference summaries', () => {
    const built = descriptionSourcesOf({
      entries: [{ id: 'pmd/Summed', summary: 'First *sentence* here. Second one.' }],
      spotbugs: { rules: { XX_TITLE: { anchor: 'xx-a-plain-title' } } },
      own: { java: { Mine: 'My own text' }, typescript: { Typed: 'Typed text' } },
    });
    const table = [
      'Mine\town',
      'Titled\tspotbugs/XX_TITLE',
      'Summed\tpmd/Summed',
      'Missing\tspotbugs/XX_MISSING',
    ].join('\n');

    expect(() => refreshedTable('java', table, built)).toThrow(
      'Missing: the rule reference has no entry spotbugs/XX_MISSING',
    );
    expect(refreshedTable('java', table.split('\n').slice(0, 3).join('\n'), built)).toBe(
      'Mine\town\tMy own text\nTitled\tspotbugs/XX_TITLE\tA plain title\n' +
        'Summed\tpmd/Summed\tFirst sentence here.\n',
    );
    expect(refreshedTable('typescript', 'Typed\town\n', built)).toBe('Typed\town\tTyped text\n');
    expect(() => refreshedTable('typescript', 'Mine\town\n', built)).toThrow(
      'Mine: no text in core/reference/engine/own-descriptions.json',
    );
  });
});
