import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findingsSchemaErrors } from '../../../../core/diff/comparison/test-support/findings-schema-check.mts';
import { fieldOf, fieldsOf, listOf } from '../../../../shared/values/readers.mts';
import {
  runSnapshot,
  useCleanProjects,
} from '../../../typescript/preset/clean-projects/test-support/clean-project.mts';

const fixtureRoot = path.join(import.meta.dirname, '../fixtures/js-clean');
const FIXTURE_TIMEOUT_MS = 300_000;
const SOURCE_FILES = 6;

describe('a full run of the js-clean fixture project', () => {
  const projects = useCleanProjects(process.env);

  it(
    'passes `nitpicker --all --metrics` with no enforceable findings',
    async () => {
      const { exitCode, stderrText, summary, toolErrors, ...result } = await runSnapshot(
        projects.createProject({ fixtureRoot, name: 'js-clean' }),
        ['--metrics'],
      );
      const findings = listOf(result.findings).map(fieldsOf);

      expect(stderrText).toBe('');
      expect(findings.filter(({ classification }) => classification === 'enforceable')).toEqual([]);
      expect(toolErrors).toEqual([]);
      expect(findingsSchemaErrors(findings)).toEqual([]);
      expect(fieldOf(summary, 'overallStatus')).toBe('clean');
      expect(listOf(fieldOf(summary, 'tools')).length).toBeGreaterThan(10);
      const crap = findings.find(
        ({ tool, identity }) => tool === 'crap' && identity === 'summary:files',
      );
      expect(fieldOf(fieldOf(crap, 'metric'), 'value')).toBe(SOURCE_FILES);
      expect(exitCode).toBe(0);
    },
    FIXTURE_TIMEOUT_MS,
  );
});
