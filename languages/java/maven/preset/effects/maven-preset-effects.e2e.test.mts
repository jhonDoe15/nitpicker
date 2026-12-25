import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeEach, describe, expect, it } from 'vitest';
import { fieldOf, fieldsOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { collectJavaFindings } from '../../../adapters/java-diff.mts';
import { INIT_SCRIPT } from '../../../catalog/java-build.mts';
import {
  effectsSummary,
  JAVA_BATCHED_EFFECTS,
  JAVA_EFFECTS_FIXTURE,
  JAVA_LOOP_LINES,
  loopLines,
} from '../../../adapters/effects/test-support/effects-projects.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { startGradleEffects } from '../../../builds/effects/gradle-effects.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
// The rules run only on the engine, which the e2e jobs may not carry. The cases skip at run time so
// the suite flag still lists them.
const engineOn = findEngine(process.env) !== undefined;
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const maven = process.env['NITPICKER_MAVEN'];
const POM = path.resolve(import.meta.dirname, '../../fixtures/effects');
const roots: string[] = [];
const BATCH_SETTING = `spring:\n  jpa:\n    properties:\n      hibernate.default_batch_fetch_size: \${BATCH:16}\n`;

function copyOf(...sources: string[]) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-effects-'));
  roots.push(root);
  for (const source of sources) {
    cpSync(source, root, { recursive: true });
  }
  return root;
}

function readReport(root: string, directory: string) {
  const report = parseJson(
    readFileSync(path.join(root, directory, 'nitpicker', 'effects.json'), 'utf8'),
  );
  return { ...fieldsOf(report), violations: listOf(fieldOf(report, 'violations')) };
}

describe.skipIf(!enabled)('the effects engine on Maven builds', () => {
  beforeEach((context) => {
    context.skip(
      !engineOn,
      'the effects rules run only on the engine, and this job has no engine binary',
    );
  });

  afterAll(() => {
    for (const root of roots.splice(0)) {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('reports what Gradle reports, one finding per line next to PMD, and reads the batch fetch size', () => {
    const gradleProject = copyOf(JAVA_EFFECTS_FIXTURE);
    const mavenProject = copyOf(JAVA_EFFECTS_FIXTURE, POM);
    for (const name of ['build.gradle', 'settings.gradle']) {
      rmSync(path.join(mavenProject, name));
    }
    const resources = path.join(mavenProject, 'src', 'main', 'resources');
    mkdirSync(resources, { recursive: true });
    writeFileSync(path.join(resources, 'application.yml'), BATCH_SETTING);
    const result = spawnSync(
      gradle,
      [
        '--console=plain',
        '--quiet',
        '-Pnitpicker.effects.options=batchFetchSize=16',
        '-I',
        INIT_SCRIPT,
        'nitpickerEffects',
      ],
      { cwd: gradleProject, encoding: 'utf8', timeout: 120_000 },
    );
    startGradleEffects([path.join(gradleProject, 'build', 'nitpicker')], {
      environment: process.env,
    })();
    const findings = collectJavaFindings(mavenProject, { maven, policy: {} });

    expect({ status: result.status, stderr: result.status === 0 ? '' : result.stderr }).toEqual({
      status: 0,
      stderr: '',
    });
    expect(readReport(mavenProject, 'target')).toEqual(readReport(gradleProject, 'build'));
    expect(effectsSummary(readReport(mavenProject, 'target'))).toEqual(JAVA_BATCHED_EFFECTS);
    expect(loopLines(findings, 'pmd', JAVA_LOOP_LINES.loops)).toEqual(JAVA_LOOP_LINES.pmd);
    expect(loopLines(findings, 'effects', JAVA_LOOP_LINES.loops)).toEqual(JAVA_LOOP_LINES.effects);
    expect(loopLines(findings, 'pmd', JAVA_LOOP_LINES.allowed)).toEqual([]);
  }, 180_000);
});
