import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  javaFindingsOf,
  projectWithKotlinReports,
  removeTemporaryProjects,
} from '../__tests__/kotlin-report-project.mts';

vi.mock('../../kotlin/scan/kotlin-scan.mts', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  readKotlinSourceFindings: () => {
    throw new TypeError('pattern.exec is not a function');
  },
}));

afterEach(removeTemporaryProjects);

describe('readJavaFindings with a crash in one group of Kotlin checks', () => {
  it('keeps the findings of the build tools and reports the crash as a tool error', () => {
    const findings = javaFindingsOf(projectWithKotlinReports(), { preset: 'kotlin' });
    const errors = findings.filter((finding) => finding.rule === 'internal-error');

    expect(errors.map(({ tool, rule, identity }) => [tool, rule, identity])).toEqual([
      ['kotlin', 'internal-error', 'internal-error:source'],
    ]);
    expect(findings.filter((finding) => finding.tool === 'detekt')).not.toHaveLength(0);
  });
});
