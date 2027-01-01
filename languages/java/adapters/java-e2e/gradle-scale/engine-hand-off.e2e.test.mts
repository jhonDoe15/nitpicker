import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';
import { SPOTBUGS_NOTICE } from '../../../builds/test-support/engine-writing.mts';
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
    },
    TEST_TIMEOUT_MS,
  );

  it(
    'has a run note for SpotBugs settings of the project',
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
    },
    TEST_TIMEOUT_MS,
  );

  it(
    'under the Kotlin preset is only a module that applies a Kotlin plugin',
    (context) => {
      context.skip(findEngine(process.env) === undefined, 'the engine takes the Java module');
      const root = project({
        'settings.gradle': "rootProject.name = 'shops'\ninclude 'till', 'shared', 'plain'\n",
        'build.gradle':
          "plugins {\n  id 'org.jetbrains.kotlin.jvm' version '2.0.21' apply false\n" +
          "  id 'org.jetbrains.kotlin.multiplatform' version '2.0.21' apply false\n}\n",
        'till/build.gradle':
          "plugins { id 'org.jetbrains.kotlin.jvm' }\nrepositories { mavenCentral() }\n",
        'shared/build.gradle':
          "plugins { id 'java'; id 'org.jetbrains.kotlin.multiplatform' }\n" +
          'repositories { mavenCentral() }\nkotlin { jvm { withJava() } }\n',
        'shared/src/jvmMain/java/demo/Till.java': 'package demo;\n\npublic final class Till {}\n',
        'till/src/main/kotlin/demo/Drawer.kt': 'package demo\n\nclass Drawer\n',
        ...under('till', SHOP),
        'plain/build.gradle':
          "plugins { id 'java' }\nrepositories { mavenCentral() }\n" +
          "dependencies { implementation 'org.slf4j:slf4j-api:2.0.16' }\n" +
          "sourceSets.main.output.classesDirs.from('more')\n",
        ...under('plain', SHOP),
      });
      mkdirSync(path.join(root, 'plain', 'more'));
      const planFile = path.join(root, 'plain/build/nitpicker/spotbugs-engine-plan.json');

      runTask(root, { task: 'nitpickerSpotbugs' });
      const underJavaPreset = readFileSync(planFile, 'utf8');
      rmSync(planFile);
      runTask(root, {
        task: 'nitpickerSpotbugs',
        properties: ['-Pnitpicker.kotlin=true'],
      });

      expect(noticeIn(root, 'plain')).toBeUndefined();
      expect(readFileSync(planFile, 'utf8')).toBe(underJavaPreset);
      const kotlinNote = ranInstead(
        'with the Kotlin preset SpotBugs reads the Java classes next to the Kotlin ones',
      );
      expect(noticeIn(root, 'till')).toEqual(kotlinNote);
      expect(noticeIn(root, 'shared')).toEqual(kotlinNote);
    },
    TEST_TIMEOUT_MS,
  );
});
