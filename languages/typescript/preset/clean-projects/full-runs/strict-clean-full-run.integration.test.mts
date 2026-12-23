import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findingsSchemaErrors } from '../../../../../core/diff/comparison/test-support/findings-schema-check.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { runSnapshot, useCleanProjects, viewFindings } from '../test-support/clean-project.mts';

const fixtureRoot = path.join(import.meta.dirname, '../../fixtures/strict-clean');
const FIXTURE_TIMEOUT_MS = 300_000;

describe('a full run of the strict-clean fixture project', () => {
  const projects = useCleanProjects(process.env);

  it(
    'passes `nitpicker --all` with no enforceable findings',
    async () => {
      const { exitCode, stderrText, summary, toolErrors, findings } = await runSnapshot(
        projects.createProject({ fixtureRoot, name: 'strict-clean' }),
      );

      expect(stderrText).toBe('');
      expect(
        viewFindings(findings).filter(({ classification }) => classification === 'enforceable'),
      ).toEqual([]);
      expect(toolErrors).toEqual([]);
      expect(findingsSchemaErrors(findings)).toEqual([]);
      expect(fieldOf(summary, 'overallStatus')).toBe('clean');
      expect(fieldOf(summary, 'enforceableFindings')).toBe(0);
      expect(listOf(fieldOf(summary, 'tools')).length).toBeGreaterThan(10);
      expect(exitCode).toBe(0);
    },
    FIXTURE_TIMEOUT_MS,
  );
});
