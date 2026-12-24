import { describe, expect, it } from 'vitest';
import { yamlDocuments } from '../../../core/tooling/yaml/yaml-documents.mts';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { foreignKeyGate } from './foreign-key-gate.mts';

const project = useTempProjects('nitpicker-gate-');

const CHANGELOG = [
  'databaseChangeLog:',
  '  - changeSet:',
  '      changes:',
  '        - addForeignKeyConstraint:',
  '            baseTableName: a',
  '            baseColumnNames: b_id',
  '',
].join('\n');

describe('foreignKeyGate', () => {
  it('closes on migrations that declare keys only when it can read their YAML', () => {
    const root = project({ 'db/changelog/keys.yaml': CHANGELOG });

    expect(foreignKeyGate(root, yamlDocuments)('A.java')).toBe(false);
    expect(foreignKeyGate(root)('A.java')).toBe(true);
    expect(foreignKeyGate(root, 'not a parser')('A.java')).toBe(true);
  });
});
