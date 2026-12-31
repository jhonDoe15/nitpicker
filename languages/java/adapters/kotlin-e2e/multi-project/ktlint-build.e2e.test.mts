import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { gradle, kotlinE2eEnabled } from '../__tests__/kotlin-e2e-project.mts';

const BUILD_TIMEOUT_MS = 180_000;
const INIT_SCRIPT = path.resolve(import.meta.dirname, '../../../gradle/nitpicker.init.gradle');
const PLUGIN = 'plugins { kotlin("jvm") }\nrepositories { mavenCentral() }\n';
const UNFORMATTED = 'package demo\n\nimport kotlin.math.*\n\nfun f( a:Int )=a+1\n';
const MODULES = ['app', 'lib', 'hidden'];
const PROJECT = {
  'settings.gradle.kts': `rootProject.name = "demo"\ninclude("app", "lib", "hidden")\n`,
  'build.gradle.kts': 'plugins {\n    kotlin("jvm") version "2.4.21" apply false\n}\n',
  'app/build.gradle.kts': PLUGIN,
  'app/src/main/kotlin/demo/App.kt': UNFORMATTED,
  'app/src/main/kotlin/demo/With space.kt': UNFORMATTED,
  'app/src/test/kotlin/demo/AppTest.kt': UNFORMATTED,
  'lib/build.gradle.kts': `${PLUGIN}kotlin { sourceSets.main { kotlin.srcDir("extra"); kotlin.exclude("**/Left.kt") } }\n`,
  'lib/src/main/kotlin/demo/Broken.kt': 'fun f( {\n',
  'lib/src/main/kotlin/demo/Left.kt': UNFORMATTED,
  'lib/extra/Extra.kt': UNFORMATTED,
  'hidden/build.gradle.kts': `${PLUGIN}kotlin { sourceSets.main { kotlin.srcDir(".sources") } }\n`,
  'hidden/.sources/Hidden.kt': UNFORMATTED,
};

describe.skipIf(!kotlinE2eEnabled)('ktlint in a Gradle build of several Kotlin projects', () => {
  let root: string;

  function reportsOf(name: string, modules: readonly string[], tasks: readonly string[]) {
    const reports = path.join(root, name);
    execFileSync(
      gradle,
      [
        '--no-configuration-cache',
        '--init-script',
        INIT_SCRIPT,
        '-Pnitpicker.kotlin=true',
        '-Pnitpicker.kotlin.formatter=ktlint',
        `-Pnitpicker.reportDir=${reports}`,
        ...tasks,
      ],
      { cwd: root, stdio: 'pipe', timeout: BUILD_TIMEOUT_MS },
    );
    return modules.map((module): unknown =>
      JSON.parse(readFileSync(path.join(reports, `module-${module}`, 'ktlint.sarif'), 'utf8')),
    );
  }

  function buildReport(): string {
    return path.join(root, 'app/build/tmp/nitpickerKtlintBuild/ktlint.sarif');
  }

  beforeAll(() => {
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker-ktlint-build-'));
    for (const [file, text] of Object.entries(PROJECT)) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), text);
    }
  });

  afterAll(() => {
    if (typeof root === 'string') {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it(
    'runs once for the build and gives each project the report of a run of its own',
    () => {
      const alone = MODULES.flatMap((module) =>
        reportsOf(`alone-${module}`, [module], [`:${module}:nitpickerKtlint`]),
      );
      const isStartedForOne = existsSync(buildReport());
      const together = reportsOf('together', MODULES, ['nitpickerKtlint']);
      const shared = readFileSync(buildReport(), 'utf8');

      expect(together).toEqual(alone);
      expect(isStartedForOne).toBe(false);
      expect(
        ['app/src/test', 'lib/extra', 'Hidden.kt'].map((part) => shared.includes(part)),
      ).toEqual([true, true, false]);
    },
    BUILD_TIMEOUT_MS,
  );
});
