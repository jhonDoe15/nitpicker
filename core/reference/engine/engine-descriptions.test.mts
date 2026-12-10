import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  ENGINE_DESCRIPTION_TABLES,
  readDescriptionSources,
  refreshedTable,
  spotbugsTitle,
  tableFile,
} from './engine-descriptions.mts';

describe('engine rule descriptions', () => {
  const sources = readDescriptionSources();

  it.each(ENGINE_DESCRIPTION_TABLES)(
    'the %s table matches the rule reference (refresh with --write)',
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
});
