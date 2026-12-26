import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { isFile } from '../../../../shared/filesystem.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { exceptionHint } from '../../../../shared/rules/exceptions.mts';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { programSources } from '../../maven/programs/helper-programs.mts';
import { JOBS_CHECK, SAMPLES } from './test-support/jobs-sources.mts';
import { runInitScriptGradleWith, writeJobsProject } from './test-support/jobs-project.mts';
import {
  WIRED,
  OWNER,
  BEAN,
  APPLICATION,
  CONFIGURATION,
  NAMES,
  MIGRATION,
  STEPS,
  DEPENDENCIES,
  SEGMENTS,
  LEVEL_FORMS,
} from './test-support/e2e-sources.mts';
import { readErrorProneFindings } from './java-errorprone.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../test-support/gradle-e2e.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';

const BREAK_ONLY_THE_EXTRA_COMPILE = `
tasks.named('nitpickerErrorProneEngine') {
    doFirst { file('src/main/java/demo/Broken.java').text = 'package demo; class Broken { int x = "s"; }' }
}
`;

const NULLAWAY_FORM =
  'Annotate what may be null with the @Nullable the project already uses ' +
  "(JSpecify's org.jspecify.annotations.Nullable if it uses none) and check it before use; " +
  'otherwise give it a non-null value.';
const projects: string[] = [];

function hint(check: string, file: string): string {
  return textOf(exceptionHint(`errorprone/${check}`, file));
}

const FULL_PROJECT = {
  'src/main/java/demo/Wired.java': WIRED,
  'src/main/java/demo/Owner.java': OWNER,
  'src/main/java/demo/Bean.java': BEAN,
  'src/main/java/demo/DemoApplication.java': APPLICATION,
  'src/main/java/demo/Beans.java': CONFIGURATION,
  'src/main/java/demo/Names.java': NAMES,
  'src/test/java/demo/JobsCheck.java': JOBS_CHECK,
  'src/test/java/demo/samples/Samples.java': SAMPLES,
};

function writeProject(build: string, sources: Readonly<Record<string, string>>): string {
  const root = writeJobsProject('nitpicker-errorprone-e2e-', {
    'build.gradle': `plugins {\n    id 'java'\n}\n${build}`,
    ...sources,
  });
  projects.push(root);
  return root;
}

function project(extraBuild = '') {
  return writeProject(`${DEPENDENCIES}${extraBuild}`, FULL_PROJECT);
}

function runGradle(root: string, ...tasks: readonly string[]): SpawnSyncReturns<string> {
  return runInitScriptGradleWith(
    { ...process.env, NITPICKER_ENGINE: 'off' },
    gradle,
    root,
    ...tasks,
  );
}

function regularClass(root: string): Buffer {
  return readFileSync(path.join(root, 'build/classes/java/main/demo/Jobs.class'));
}

describe.skipIf(!enabled)('Error Prone through the init script', () => {
  let root: string;
  let regularBefore: Buffer;
  let run: SpawnSyncReturns<string>;

  beforeAll(() => {
    root = project();
    runGradle(root, 'classes');
    regularBefore = regularClass(root);
    run = runGradle(root, 'nitpickerErrorProne');
  }, 300_000);

  afterAll(() => {
    for (const directory of projects.splice(0)) rmSync(directory, { recursive: true, force: true });
  });

  it('reports ignored results, main-code nulls and utility classes, but not framework fields or Spring config', () => {
    expect(run.status).toBe(0);
    const findings = readErrorProneFindings({
      reportRoot: path.join(root, 'build/nitpicker'),
      roots: [root],
      lintedRoots: ['src/main/java', 'src/test/java'],
    });

    expect(
      findings.map(({ tool, rule, path: file, location, message }) => [
        tool,
        rule,
        file,
        fieldOf(location, 'line'),
        message,
      ]),
    ).toEqual([
      [
        'errorprone',
        'NullAway',
        'src/main/java/demo/Bean.java',
        4,
        `@NonNull field 'name' not initialized. ${NULLAWAY_FORM} ${hint('NullAway', 'src/main/java/demo/Bean.java')}`,
      ],
      [
        'errorprone',
        'FutureReturnValueIgnored',
        'src/main/java/demo/Jobs.java',
        13,
        `Return value of methods returning Future must be checked. Ignoring returned Futures suppresses exceptions thrown from the code that completes the Future. Did you mean 'var unused = executor.submit(this::count);' or to remove this line? ${hint('FutureReturnValueIgnored', 'src/main/java/demo/Jobs.java')}`,
      ],
      [
        'errorprone',
        'NullAway',
        'src/main/java/demo/Jobs.java',
        26,
        'returning @Nullable expression from method with @NonNull return type. ' +
          `${NULLAWAY_FORM} ${hint('NullAway', 'src/main/java/demo/Jobs.java')}`,
      ],
      [
        'errorprone',
        'PrivateConstructorForUtilityClass',
        'src/main/java/demo/Names.java',
        5,
        'Classes which are not intended to be instantiated should be made non-instantiable with a ' +
          'private constructor. This includes utility classes (classes with only static members), ' +
          "and the main class. Did you mean 'public final class Names {'? " +
          hint('PrivateConstructorForUtilityClass', 'src/main/java/demo/Names.java'),
      ],
      [
        'errorprone',
        'NullAway',
        'src/main/java/demo/Owner.java',
        24,
        'returning @Nullable expression from method with @NonNull return type. ' +
          `${NULLAWAY_FORM} ${hint('NullAway', 'src/main/java/demo/Owner.java')}`,
      ],
      [
        'errorprone',
        'CheckReturnValue',
        'src/test/java/demo/JobsCheck.java',
        7,
        'The result of `count()` must be used. Use the result, or make the method return void if ' +
          'callers do not need it. Did you mean to remove this line? ' +
          hint('CheckReturnValue', 'src/test/java/demo/JobsCheck.java'),
      ],
      [
        'errorprone',
        'CheckReturnValue',
        'src/test/java/demo/JobsCheck.java',
        8,
        'The result of `make()` must be used. Use the result, or make the method return void if ' +
          'callers do not need it. Did you mean to remove this line? ' +
          hint('CheckReturnValue', 'src/test/java/demo/JobsCheck.java'),
      ],
    ]);
  });

  it('records the annotations of every class around a diagnostic, so a nested class is spared too', () => {
    const report = ['errorprone.json', 'errorprone-engine.json']
      .map((name) => path.join(root, 'build/nitpicker', name))
      .filter((file) => isFile(file))
      .flatMap((file) => listOf(parseJson(readFileSync(file, 'utf8'))));

    expect(
      report
        .filter((entry) => textOf(fieldOf(entry, 'file')).endsWith('Beans.java'))
        .map((entry) => [
          fieldOf(entry, 'line'),
          textOf(fieldOf(entry, 'message')).split(']')[0],
          listOf(fieldOf(entry, 'classAnnotations')).includes(
            'org.springframework.context.annotation.Configuration',
          ),
        ]),
    ).toStrictEqual([
      [6, '[PrivateConstructorForUtilityClass', true],
      [12, '[PrivateConstructorForUtilityClass', true],
    ]);
  });

  it('keeps --release unless an --add-exports or --patch-module names a JDK module', () => {
    const work = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-levels-')));
    projects.push(work);
    writeFileSync(
      path.join(work, 'LevelProbe.java'),
      'public class LevelProbe {\n  public static void main(String[] args) {\n' +
        '    var options = nitpicker.errorprone.arguments.JavacOptions.of(java.util.List.of(args), java.util.List.of());\n' +
        '    System.out.println(String.join(" ", options));\n' +
        '  }\n}\n',
    );
    const runner = programSources(path.join(GRADLE_DIRECTORY, 'errorprone/report'), {
      recursive: true,
    });
    spawnSync('javac', ['-d', work, ...runner, path.join(work, 'LevelProbe.java')], {
      encoding: 'utf8',
      timeout: GRADLE_STEP_TIMEOUT_MS,
    });
    function options(...args: readonly string[]): string {
      return spawnSync('java', ['-cp', work, 'LevelProbe', ...args], {
        encoding: 'utf8',
        timeout: GRADLE_STEP_TIMEOUT_MS,
      }).stdout.trim();
    }
    function project(option: string): string[] {
      return [`--project-arg=${option}`, '--project-arg=java.base/java.lang=ALL-UNNAMED'];
    }

    expect([
      options('--release=17', ...project('--add-opens')),
      options('--release=17', ...project('--add-exports')),
      options('--release=21', '--project-arg=--patch-module', '--project-arg=java.base=stubs.jar'),
      options('--release=21', '--project-arg=--patch-module=java.base=stubs.jar'),
      options('--release=21', '--project-arg=--patch-module=shop.orders=build/extra'),
    ]).toStrictEqual([
      '--release 17 -sourcepath',
      '--add-exports=java.base/java.lang=ALL-UNNAMED -source 17 -target 17 -sourcepath',
      '--patch-module=java.base=stubs.jar -source 21 -target 21 -sourcepath',
      '--patch-module=java.base=stubs.jar -source 21 -target 21 -sourcepath',
      '--patch-module=shop.orders=build/extra --release 21 -sourcepath',
    ]);
  });

  it('compiles into its own directory and leaves the regular compile alone', () => {
    expect(
      existsSync(path.join(root, 'build/nitpicker/errorprone/classes/main/demo/Jobs.class')),
    ).toBe(true);
    expect(regularClass(root).equals(regularBefore)).toBe(true);
  });

  it('notes a setup gap with an empty report, and keeps the build going, when only its own compile fails', () => {
    const broken = project(BREAK_ONLY_THE_EXTRA_COMPILE);
    const result = runGradle(broken, 'nitpickerErrorProne');
    const reports = path.join(broken, 'build/nitpicker');

    expect(result.status, result.stderr).toBe(0);
    expect(readFileSync(path.join(reports, 'errorprone-skipped.txt'), 'utf8')).toBe(
      'Error Prone could not compile the sources the build compiled itself, so its checks did not run: ' +
        'src/main/java/demo/Broken.java:1: incompatible types: java.lang.String cannot be converted to int\n',
    );
    expect(readFileSync(path.join(reports, 'errorprone.json'), 'utf8')).toBe('[]\n');
  }, 180_000);

  it('turns off a check that crashes, names it, and keeps the findings of the others', () => {
    const crashing = writeProject(DEPENDENCIES, { 'src/main/java/demo/Segments.java': SEGMENTS });
    const settings = path.join(crashing, 'errorprone-settings.json');
    writeFileSync(settings, JSON.stringify(['-Xep:ForEachIterable:WARN']));
    const turnedOn = `-Pnitpicker.errorprone.settings=${settings}`;
    const result = runGradle(crashing, turnedOn, 'nitpickerErrorProne');
    const findings = readErrorProneFindings({
      reportRoot: path.join(crashing, 'build/nitpicker'),
      roots: [crashing],
      lintedRoots: ['src/main/java'],
    });

    expect(result.status, result.stderr).toBe(0);
    expect(findings.some((finding) => finding['rule'] === 'FutureReturnValueIgnored')).toBe(true);
    expect(
      findings
        .filter((finding) => finding['classification'] === 'tool-error')
        .map((finding) => finding['message']),
    ).toEqual([
      "Error Prone's ForEachIterable check crashed on src/main/java/demo/Segments.java:13 " +
        '(java.lang.AssertionError: isSameType UNKNOWN), so it did not check that file; its findings in the ' +
        'other files and the findings of the other checks are kept. The crash is an Error Prone bug, not a ' +
        'problem in this code.',
    ]);
  }, 180_000);

  it('keeps IdentifierName on the other files when it crashes on a private enum, and reports the enum', () => {
    const crashing = writeProject(DEPENDENCIES, {
      'src/main/java/demo/Migration.java': MIGRATION,
      'src/main/java/demo/Steps.java': STEPS,
    });
    const result = runGradle(crashing, 'nitpickerErrorProne');
    const findings = readErrorProneFindings({
      reportRoot: path.join(crashing, 'build/nitpicker'),
      roots: [crashing],
      lintedRoots: ['src/main/java'],
    });

    expect(result.status, result.stderr).toBe(0);
    expect(
      findings
        .filter((finding) => ['IdentifierName', 'check-crashed'].includes(textOf(finding['rule'])))
        .map((finding) => [
          finding['rule'],
          finding['path'],
          fieldOf(finding['location'], 'line'),
          finding['classification'],
        ]),
    ).toEqual([
      ['IdentifierName', 'src/main/java/demo/Migration.java', 5, 'enforceable'],
      ['IdentifierName', 'src/main/java/demo/Steps.java', 4, 'enforceable'],
      ['check-crashed', '.', undefined, 'descriptive'],
    ]);
  }, 180_000);

  it.each(LEVEL_FORMS)(
    'compiles a project built with %s in the same form',
    (_, build, files) => {
      const levelRoot = writeProject(build, files);
      const result = runGradle(levelRoot, 'nitpickerErrorProne');
      const rules = readErrorProneFindings({
        reportRoot: path.join(levelRoot, 'build/nitpicker'),
        roots: [levelRoot],
        lintedRoots: ['src/main/java'],
      }).map((finding) => finding['rule']);

      expect([result.status, rules.includes('FutureReturnValueIgnored')]).toStrictEqual([0, true]);
    },
    180_000,
  );
});
