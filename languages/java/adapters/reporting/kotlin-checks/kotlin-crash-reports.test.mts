import { afterEach, describe, expect, it } from 'vitest';
import {
  javaFindingsOf,
  projectWithKotlinReports,
  removeTemporaryProjects,
} from '../__tests__/kotlin-report-project.mts';

afterEach(removeTemporaryProjects);

describe('readJavaFindings with a crash in one group of Kotlin checks', () => {
  it('keeps the findings of the build tools and reports the crash as a tool error', () => {
    const findings = javaFindingsOf(projectWithKotlinReports(), {
      preset: 'kotlin',
      conventions: {
        get 'kotlin.detachedWorkRunners'(): string[] {
          throw new TypeError('unreadable convention');
        },
      },
    });
    const errors = findings.filter((finding) => finding.rule === 'internal-error');

    expect(errors.map(({ tool, rule, identity }) => [tool, rule, identity])).toEqual([
      ['kotlin', 'internal-error', 'internal-error:source'],
    ]);
    expect(findings.filter((finding) => finding.tool === 'detekt')).toHaveLength(7);
  });
});
