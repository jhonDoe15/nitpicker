import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import {
  metricValue,
  runSnapshot,
  useCleanProjects,
  viewFindings,
} from '../test-support/clean-project.mts';

const fixtureRoot = path.join(import.meta.dirname, '../../fixtures/jest-dom-clean');
const FIXTURE_TIMEOUT_MS = 180_000;

describe('a full run of a Jest and React Testing Library project with __tests__ folders', () => {
  const projects = useCleanProjects(process.env);

  it(
    'passes `nitpicker --all` and runs the test files Jest finds through its config',
    async () => {
      const { exitCode, stderrText, summary, toolErrors, findings } = await runSnapshot(
        projects.createProject({ fixtureRoot, name: 'jest-dom' }),
        ['--metrics'],
      );

      expect(stderrText).toBe('');
      expect(
        viewFindings(findings).filter(({ classification }) => classification === 'enforceable'),
      ).toEqual([]);
      expect(toolErrors).toEqual([]);
      expect(fieldOf(summary, 'overallStatus')).toBe('clean');
      expect(metricValue(findings, 'coverage', 'test-count')).toBe(3);
      expect(metricValue(findings, 'test-runtime', 'summary:analyzedTests')).toBe(2);
      expect(exitCode).toBe(0);
    },
    FIXTURE_TIMEOUT_MS,
  );
});
