import { appendFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { collectJavaFindings } from '../../java-diff.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { projectCopies, withGradle9Wrapper } from '../test-support/views/gradle-9.mts';
import { type Runs, ranOf } from '../test-support/views/runs.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const projects = projectCopies();
const LATE_ARTIFACT = `
def notice = tasks.register('generateNotice') {
    def file = layout.buildDirectory.file('notice/NOTICE.txt')
    outputs.file(file)
    doLast { file.get().asFile.text = 'notice\\n' }
}
configurations {
    noticeElements {
        canBeResolved = false
        attributes { attribute(Usage.USAGE_ATTRIBUTE, objects.named(Usage, 'notice')) }
    }
    notices {
        canBeConsumed = false
        attributes { attribute(Usage.USAGE_ATTRIBUTE, objects.named(Usage, 'notice')) }
    }
}
dependencies { notices project(path: ':', configuration: 'noticeElements') }
tasks.named('processResources') { from(configurations.notices) }
afterEvaluate {
    artifacts { noticeElements(notice) }
}
`;
function projectOf(): string {
  const root = projects.copy('nitpicker-late-artifacts-');
  appendFileSync(path.join(root, 'build.gradle'), LATE_ARTIFACT);
  return root;
}

function comparable(findings: readonly JavaFinding[]): string[] {
  return findings
    .filter(({ tool }) => tool !== 'test-runtime')
    .map(({ tool, rule, path: file, message }) => JSON.stringify({ tool, rule, file, message }))
    .sort();
}

afterAll(() => {
  projects.remove();
});

describe.skipIf(!enabled)(
  'Java preset on a build whose plugin adds artifacts in afterEvaluate',
  () => {
    const runs: Runs<'gradle9' | 'pinned', readonly JavaFinding[]> = {};
    beforeAll(() => {
      runs.gradle9 = collectJavaFindings(withGradle9Wrapper(gradle, projectOf()), { policy: {} });
    }, 300_000);
    beforeAll(() => {
      runs.pinned = collectJavaFindings(projectOf(), { gradle, policy: {} });
    }, 180_000);

    it('runs every tool on Gradle 9, where resolving such a build while it configures is an error', () => {
      expect(
        ranOf(runs, 'gradle9').filter(({ classification }) => classification === 'tool-error'),
      ).toEqual([]);
      expect(ranOf(runs, 'gradle9').some(({ tool }) => tool === 'pit')).toBe(true);
    });

    it('reports what the pinned Gradle reports on the same build', () => {
      expect(comparable(ranOf(runs, 'gradle9'))).toEqual(comparable(ranOf(runs, 'pinned')));
    });
  },
);
