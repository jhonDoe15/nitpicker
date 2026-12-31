import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';
import { SPOTBUGS_NOTICE } from '../../../builds/test-support/engine-writing.mts';
import { SPOTBUGS_ENGINE_SARIF } from '../../../builds/spotbugs/results/spotbugs-engine-notice.mts';
import { INIT_SCRIPT } from '../../../catalog/java-build.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../../test-support/gradle-e2e.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const TEST_TIMEOUT_MS = 180_000;
const project = temporaryProjectMaker('nitpicker-engine-hand-off-');
const EDGE = /^\s+(?<from>\S+)\s+->\s+(?<to>\S+)/u;

const SHOP: Readonly<Record<string, string>> = {
  'src/main/java/demo/Price.java': 'package demo;\n\npublic record Price(long cents) {}\n',
  'src/main/java/demo/Shop.java':
    'package demo;\n\npublic final class Shop {\n  public Price price() {\n    return new Price(5);\n  }\n}\n',
};
const KOTLIN_BUILD =
  "plugins { id 'java'; id 'org.jetbrains.kotlin.jvm' version '2.4.21' }\nrepositories { mavenCentral() }\n";
const SHOP_TEST: Readonly<Record<string, string>> = {
  'src/test/java/demo/ShopCheck.java':
    'package demo;\n\nfinal class ShopCheck {\n  Price price() {\n    return new Shop().price();\n  }\n}\n',
};

function runTask(
  root: string,
  { task, properties = [], engine }: { task: string; properties?: string[]; engine?: string },
): void {
  const { status, stdout, stderr } = spawnSync(
    gradle,
    ['--console=plain', '--no-configuration-cache', '-I', INIT_SCRIPT, ...properties, task],
    {
      cwd: root,
      encoding: 'utf8',
      timeout: GRADLE_STEP_TIMEOUT_MS,
      env: { ...process.env, ...(engine === undefined ? {} : { NITPICKER_ENGINE: engine }) },
    },
  );
  expect(status, `${stdout}\n${stderr}`).toBe(0);
}

function shopWithTests(): string {
  return project({
    'settings.gradle': "rootProject.name = 'shop'\n",
    'build.gradle': "plugins { id 'java' }\nrepositories { mavenCentral() }\n",
    ...SHOP,
    ...SHOP_TEST,
  });
}

function fakeEngine(root: string, exit: number): string {
  const file = path.join(root, 'fake-engine.sh');
  writeFileSync(
    file,
    [
      '#!/bin/sh',
      '[ "$1" = java-class-edges ] && [ "$2" = --out ] || exit 9',
      `printf '   demo.Shop -> engine.Main   classes\\n' > "$3"`,
      `printf '   demo.ShopCheck -> engine.Test   classes\\n' >> "$3"`,
      `exit ${String(exit)}`,
      '',
    ].join('\n'),
  );
  chmodSync(file, 0o755);
  return file;
}

type Edges = { readonly main: string[]; readonly test: string[] };

function edgesOf(root: string): Edges {
  const read = (name: string) =>
    readFileSync(path.join(root, 'build', 'nitpicker', name), 'utf8')
      .split('\n')
      .flatMap((line) => {
        const { from, to } = EDGE.exec(line)?.groups ?? {};
        return from === undefined || to === undefined ? [] : [`${from} ${to}`];
      })
      .toSorted();
  return { main: read('jdeps.txt'), test: read('jdeps-test.txt') };
}

const JDEPS_EDGES = {
  main: ['demo.Shop demo.Price'],
  test: ['demo.ShopCheck demo.Price', 'demo.ShopCheck demo.Shop'],
};

function withoutJdk({ main, test }: Edges): Edges {
  const own = (edge: string) => !edge.includes(' java.');
  return { main: main.filter(own), test: test.filter(own) };
}

describe.skipIf(!enabled)('the class graph of a Gradle module', () => {
  it(
    'takes the lines of the engine, and those of jdeps when the engine fails after writing some',
    () => {
      const root = shopWithTests();

      runTask(root, { task: 'nitpickerJdeps', engine: fakeEngine(root, 0) });
      expect(edgesOf(root)).toEqual({
        main: ['demo.Shop engine.Main'],
        test: ['demo.ShopCheck engine.Test'],
      });

      runTask(root, { task: 'nitpickerJdeps', engine: fakeEngine(root, 3) });
      expect(withoutJdk(edgesOf(root))).toEqual(JDEPS_EDGES);
    },
    TEST_TIMEOUT_MS,
  );

  it(
    'is the same from the engine and from jdeps',
    (context) => {
      context.skip(findEngine(process.env) === undefined, 'the engine binary builds the graph');
      const root = shopWithTests();

      runTask(root, { task: 'nitpickerJdeps' });
      const fromEngine = edgesOf(root);
      runTask(root, { task: 'nitpickerJdeps', engine: 'off' });

      expect(withoutJdk(fromEngine)).toEqual(JDEPS_EDGES);
      expect(edgesOf(root)).toEqual(fromEngine);
    },
    TEST_TIMEOUT_MS,
  );
});

function noticeIn(root: string, module: string): unknown {
  const file = path.join(root, module, 'build', 'nitpicker', 'engine-notice-spotbugs.json');
  return existsSync(file) ? parseJson(readFileSync(file, 'utf8')) : undefined;
}

function ranInstead(reason: string): unknown {
  return { ...SPOTBUGS_NOTICE, reason, failed: false, ranInstead: true };
}

function under(module: string, files: Readonly<Record<string, string>>): Record<string, string> {
  return Object.fromEntries(
    Object.entries(files).map(([file, text]) => [`${module}/${file}`, text]),
  );
}

describe.skipIf(!enabled)('a Gradle module the engine leaves to SpotBugs', () => {
  it(
    'has a run note that names the processor argument or the class folder, and no note otherwise',
    (context) => {
      context.skip(findEngine(process.env) === undefined, 'the engine takes the plain module');
      const root = project({
        'settings.gradle':
          "rootProject.name = 'shops'\ninclude 'plain', 'processed', 'extended', 'joint'\n",
        'build.gradle':
          "subprojects {\n  apply plugin: 'java'\n  repositories { mavenCentral() }\n}\n",
        'processed/build.gradle':
          "tasks.named('compileJava') { options.compilerArgs += ['--processor-module-path', projectDir.path] }\n",
        'extended/build.gradle': "sourceSets.main.output.classesDirs.from('extra')\n",
        ...under('plain', SHOP),
        ...under('processed', SHOP),
        ...under('extended', SHOP),
        'joint/build.gradle':
          "apply plugin: 'groovy'\ndependencies { implementation localGroovy() }\n",
        'joint/src/main/groovy/demo/Till.java': 'package demo;\n\npublic final class Till {}\n',
        ...under('joint', SHOP),
      });
      mkdirSync(path.join(root, 'extended', 'extra'));

      runTask(root, { task: 'nitpickerSpotbugs' });

      expect(noticeIn(root, 'plain')).toBeUndefined();
      expect(noticeIn(root, 'processed')).toEqual(
        ranInstead(
          'in module processed, the compiler arguments name annotation processors (--processor-module-path)',
        ),
      );
      expect(noticeIn(root, 'extended')).toBeUndefined();
      expect(noticeIn(root, 'joint')).toEqual(
        ranInstead('in module joint, SpotBugs reads class folders that compileJava does not write'),
      );

      const joint = noticeIn(root, 'joint');
      runTask(root, {
        task: 'nitpickerSpotbugs',
        properties: ['-Pnitpicker.kotlin=true', '--rerun-tasks'],
      });
      expect(noticeIn(root, 'joint')).toEqual(joint);
    },
    TEST_TIMEOUT_MS,
  );

  it(
    'has a run note for SpotBugs settings of the project and for the Kotlin preset',
    () => {
      const root = shopWithTests();
      const settings = path.join(root, 'spotbugs-settings.json');
      writeFileSync(settings, JSON.stringify(['-effort:min', '-high']));

      runTask(root, {
        task: 'nitpickerSpotbugs',
        properties: [`-Pnitpicker.spotbugs.settings=${settings}`],
      });
      expect(noticeIn(root, '.')).toEqual(
        ranInstead('the run uses SpotBugs settings of the project'),
      );

      runTask(root, { task: 'nitpickerSpotbugs', properties: ['-Pnitpicker.kotlin=true'] });
      expect(noticeIn(root, '.')).toBeUndefined();

      writeFileSync(path.join(root, 'build.gradle'), KOTLIN_BUILD);
      runTask(root, { task: 'nitpickerSpotbugs', properties: ['-Pnitpicker.kotlin=true'] });
      expect(noticeIn(root, '.')).toEqual(
        ranInstead(
          'in module shop, SpotBugs reads the Java classes of a Kotlin module next to the Kotlin ones',
        ),
      );
    },
    TEST_TIMEOUT_MS,
  );
});

const TILL =
  'package demo;\n\npublic final class Till {\n  final class Slot {\n    int coins;\n  }\n}\n';

function innerClassesIn(root: string, module: string): number {
  const file = path.join(root, module, 'build', 'nitpicker', SPOTBUGS_ENGINE_SARIF);
  return readFileSync(file, 'utf8').split('"ruleId":"SIC_INNER_SHOULD_BE_STATIC"').length - 1;
}

describe.skipIf(!enabled)('the Java version the engine gets for a Gradle module', () => {
  it(
    'is the one the module compiles for, not the one of the JDK',
    (context) => {
      context.skip(findEngine(process.env) === undefined, 'the engine reports the inner class');
      const root = project({
        'settings.gradle': "rootProject.name = 'tills'\ninclude 'release', 'source', 'newest'\n",
        'build.gradle':
          "subprojects {\n  apply plugin: 'java'\n  repositories { mavenCentral() }\n}\n",
        'release/build.gradle': "tasks.named('compileJava') { options.release = 17 }\n",
        'source/build.gradle': "java { sourceCompatibility = '17' }\n",
        'release/src/main/java/demo/Till.java': TILL,
        'source/src/main/java/demo/Till.java': TILL,
        'newest/src/main/java/demo/Till.java': TILL,
      });

      runTask(root, { task: 'nitpickerSpotbugs' });

      const found = ['release', 'source', 'newest'].map((module) => innerClassesIn(root, module));
      expect(found).toEqual([1, 1, 0]);
    },
    TEST_TIMEOUT_MS,
  );
});
