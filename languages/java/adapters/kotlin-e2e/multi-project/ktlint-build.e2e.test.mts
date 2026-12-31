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
const MODULES = ['app', 'lib', 'clean', 'glob'];
const VANISHING_FILE = `
if (providers.gradleProperty("vanish").isPresent) {
    gradle.taskGraph.whenReady {
        val run = allTasks.single { it.name == "nitpickerKtlintBuild" }
        val source = file("lib/extra/Extra.kt")
        val away = file("Extra.away")
        run.doFirst { check(source.renameTo(away)) }
        run.doLast { check(away.renameTo(source)) }
    }
}
`;
const PROJECT = {
  'settings.gradle.kts': `rootProject.name = "demo"\ninclude("app", "lib", "clean", "glob")\n`,
  'build.gradle.kts': `plugins {\n    kotlin("jvm") version "2.4.21" apply false\n}\n${VANISHING_FILE}`,
  'app/build.gradle.kts': PLUGIN,
  'app/src/main/kotlin/demo/App.kt': UNFORMATTED,
  'app/src/main/kotlin/demo/With space.kt': UNFORMATTED,
  'app/src/test/kotlin/demo/AppTest.kt': UNFORMATTED,
  'lib/build.gradle.kts': `${PLUGIN}kotlin { sourceSets.main { kotlin.srcDir("extra"); kotlin.exclude("**/Left.kt") } }\n`,
  'lib/src/main/kotlin/demo/Broken.kt': 'fun f( {\n',
  'lib/src/main/kotlin/demo/Left.kt': UNFORMATTED,
  'lib/extra/Extra.kt': UNFORMATTED,
  'clean/build.gradle.kts': PLUGIN,
  'clean/src/main/kotlin/demo/Clean.kt': 'package demo\n\nfun clean() = 1\n',
  'glob/build.gradle.kts': `${PLUGIN}kotlin { sourceSets.main { kotlin.srcDir("[ab]") } }\n`,
  'glob/src/main/kotlin/demo/Glob.kt': UNFORMATTED,
  'glob/[ab]/Bracket.kt': UNFORMATTED,
};

describe.skipIf(!kotlinE2eEnabled)('ktlint in a Gradle build of several Kotlin projects', () => {
  let root: string;
  let alone: unknown[];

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

  function modulesThatRanAlone(): string[] {
    return MODULES.filter((module) =>
      existsSync(path.join(root, module, 'build/tmp/nitpickerKotlinStyleWorkspace/workspace')),
    );
  }

  function withoutMirrors(): void {
    for (const module of MODULES) {
      rmSync(path.join(root, module, 'build/tmp'), { recursive: true, force: true });
    }
  }

  beforeAll(() => {
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker-ktlint-build-'));
    for (const [file, text] of Object.entries(PROJECT)) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), text);
    }
    alone = MODULES.flatMap((module) =>
      reportsOf(`alone-${module}`, [module], [`:${module}:nitpickerKtlint`]),
    );
  }, BUILD_TIMEOUT_MS);

  afterAll(() => {
    if (typeof root === 'string') {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('finds something in every project but the clean one when each runs alone', () => {
    const withFindings = MODULES.filter((_, at) =>
      JSON.stringify(alone[at]).includes('physicalLocation'),
    );

    expect(modulesThatRanAlone()).toEqual(MODULES);
    expect(withFindings).toEqual(['app', 'lib', 'glob']);
  });

  it(
    'gives each project the same report from one run for the build',
    () => {
      withoutMirrors();

      expect(reportsOf('together', MODULES, ['nitpickerKtlint'])).toEqual(alone);
      expect(modulesThatRanAlone()).toEqual(['glob']);
    },
    BUILD_TIMEOUT_MS,
  );

  it(
    'lets every project run ktlint itself when the run for the build fails',
    () => {
      withoutMirrors();

      expect(reportsOf('failed', MODULES, ['nitpickerKtlint', '-Pvanish'])).toEqual(alone);
      expect(modulesThatRanAlone()).toEqual(MODULES);
    },
    BUILD_TIMEOUT_MS,
  );
});
