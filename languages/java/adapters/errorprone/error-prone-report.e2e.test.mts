import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { programSources } from '../../maven/programs/helper-programs.mts';
import { errorProneChecks } from './checks/checks-docs.mts';

const CHECKS = errorProneChecks();

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const RUNNER_DIRECTORY = new URL('../../gradle/errorprone/', import.meta.url);
const REPORT_SOURCES = programSources(fileURLToPath(new URL('report', RUNNER_DIRECTORY)), {
  recursive: true,
});
const REPORT_PROGRAM = 'nitpicker.errorprone.ErrorProneReport';
const CHECKS_FILE = fileURLToPath(new URL('checks.json', RUNNER_DIRECTORY));
const JAVA_TIMEOUT_MS = 120_000;
const IMMUTABLE_CLASS = 'com/google/errorprone/annotations/Immutable.class';
const PROBE = `import java.nio.file.*;
import java.util.*;
import nitpicker.errorprone.arguments.*;
import nitpicker.errorprone.flags.*;
import nitpicker.errorprone.jobs.*;
import nitpicker.errorprone.sources.*;

public final class Probe {
  public static void main(String[] args) throws Exception {
    List<String> rest = List.of(args).subList(1, args.length);
    switch (args[0]) {
      case "flags" -> System.out.print(new PluginFlags(Checks.read(Path.of(rest.get(0))), List.of(),
          Boolean.parseBoolean(rest.get(1)) ? EnumSet.of(PluginFlags.Trait.TEST, PluginFlags.Trait.IMMUTABLE_IN_REACH)
              : EnumSet.of(PluginFlags.Trait.TEST)).argument(List.of()));
      case "generated" -> {
        List<String> input = Files.readAllLines(Path.of(rest.get(0)));
        List<String> declared =
            input.subList(2, input.size()).stream().map(flag -> "--errorprone-flag=" + flag).toList();
        List<String> lines = Exclusions.withoutGenerated(
            List.of("--skip-generated", "--generated-root=" + input.get(0)), declared);
        String prefix = "--errorprone-flag=-XepExcludedPaths:";
        String pattern = lines.stream().filter(line -> line.startsWith(prefix)).findFirst().orElse(prefix)
            .substring(prefix.length());
        String path = new java.net.URI("file", null, input.get(1), null).getPath();
        boolean matches = java.util.regex.Pattern.compile(pattern).matcher(path).matches();
        System.out.print(String.join(" ", lines) + "\\n" + matches);
      }
      case "own" -> {
        System.out.print(String.join(" ", SourceSet.ownOutput(rest.subList(1, rest.size()), rest.get(0))));
      }
      case "processed" -> {
        String flag = Exclusions.withoutGenerated(List.of("-s", rest.get(0)), List.of()).get(0);
        String pattern = flag.substring(flag.indexOf(':') + 1);
        System.out.print(java.util.regex.Pattern.compile(pattern).matcher(rest.get(1)).matches());
      }
      case "whole" -> System.out.print(ArgumentsFile.wholeSources(rest));
      case "tools" -> System.out.print(ArgumentsFile.withTools(rest.subList(1, rest.size()), rest.get(0)));
      case "slices" ->
          Slices.of(rest, Integer.getInteger("nitpicker.errorprone.workers"))
              .forEach(slice -> System.out.println(slice.size()));
      case "options" -> System.out.print(JavacOptions.of(rest, List.of()));
      case "modular" -> System.out.print(JavacOptions.of(rest, List.of("src/module-info.java")));
      default -> System.out.print(
          ImmutableReach.within(List.of("-classpath", rest.get(0)), rest.subList(1, rest.size())));
    }
  }
}
`;

describe.runIf(enabled)(
  'ErrorProneReport flags from checks.json, as Gradle and Maven run it',
  () => {
    let work: string;
    let compiled: SpawnSyncReturns<string>;

    beforeAll(() => {
      work = mkdtempSync(path.join(tmpdir(), 'nitpicker-error-prone-report-'));
      writeFileSync(path.join(work, 'Probe.java'), PROBE);
      compiled = spawnSync(
        'javac',
        ['-d', work, ...REPORT_SOURCES, path.join(work, 'Probe.java')],
        {
          encoding: 'utf8',
          timeout: JAVA_TIMEOUT_MS,
        },
      );
    });

    afterAll(() => {
      rmSync(work, { recursive: true, force: true });
    });

    function probe(args: readonly string[], flags: readonly string[] = []): string {
      const run = spawnSync(
        'java',
        ['-Dstdout.encoding=UTF-8', ...flags, '-cp', work, 'Probe', ...args],
        {
          encoding: 'utf8',
          timeout: JAVA_TIMEOUT_MS,
        },
      );
      expect(run.status, run.stderr).toBe(0);
      return run.stdout;
    }

    function sources(count: number, text = 'class A {}'): string[] {
      const directory = mkdtempSync(path.join(work, 'sources-'));
      return Array.from({ length: count }, (_, index) => {
        const file = path.join(directory, `A${String(index)}.java`);
        writeFileSync(file, text);
        return file;
      });
    }

    it('turns on the enable list and off the disable list, and leaves the defaultOff checks to Error Prone', () => {
      const flags = probe(['flags', CHECKS_FILE, 'true']);

      expect(compiled.status, compiled.stderr).toBe(0);
      expect(flags).toBe(
        [
          '-Xplugin:ErrorProne',
          '-XepAllErrorsAsWarnings',
          '-XepCompilingTestOnlyCode',
          ...CHECKS.enable.map((check) => `-Xep:${check}:WARN`),
          ...CHECKS.disable.map((check) => `-Xep:${check}:OFF`),
          ...CHECKS.testOff.map((check) => `-Xep:${check}:OFF`),
          '-Xep:NullAway:OFF',
        ].join(' '),
      );
      expect(CHECKS.defaultOff).not.toStrictEqual([]);
      expect(CHECKS.defaultOff.filter((check) => flags.includes(`-Xep:${check}:`))).toStrictEqual(
        [],
      );
    });

    it('turns the Immutable check off when its annotation is out of reach, before the project flags', () => {
      const flags = probe(['flags', CHECKS_FILE, 'false']).split(' ');

      expect(flags.slice(0, 3)).toEqual([
        '-Xplugin:ErrorProne',
        '-XepAllErrorsAsWarnings',
        '-Xep:Immutable:OFF',
      ]);
    });

    it('finds the Immutable annotation on the classpath or named in the sources', () => {
      const classes = mkdtempSync(path.join(work, 'classes-'));
      const [plain = '', annotated = ''] = [
        ...sources(1),
        ...sources(1, '@Immutable final class A {}'),
      ];

      expect(probe(['reach', classes, plain])).toBe('false');
      expect(probe(['reach', classes, annotated])).toBe('true');
      mkdirSync(path.dirname(path.join(classes, IMMUTABLE_CLASS)), { recursive: true });
      writeFileSync(path.join(classes, IMMUTABLE_CLASS), '');
      expect(probe(['reach', classes, plain])).toBe('true');
    });

    describe('leaving generated roots out', () => {
      const root = '/work/my app ü [1]/build/generated';

      function generated(file: string, declared: readonly string[] = []): string[] {
        const input = path.join(mkdtempSync(path.join(work, 'generated-')), 'input.txt');
        writeFileSync(input, [root, file, ...declared].join('\n'), 'utf8');
        return probe(['generated', input]).split('\n');
      }

      it('excludes the files under a root whose name has spaces, a non-ASCII letter and a bracket', () => {
        const [flags = '', matches] = generated(`${root}/proto/Api.java`);

        expect(matches).toBe('true');
        expect(flags.split(' ')).toEqual([
          '--errorprone-flag=-XepExcludedPaths:.*(?:/work/my\\x{20}app\\x{20}ü\\x{20}\\[1\\]/build/generated)/.*',
        ]);
      });

      it('leaves hand-written files and look-alike directories alone', () => {
        expect(generated('/work/my app ü [1]/src/main/java/Hand.java')[1]).toBe('false');
        expect(generated('/work/my app ü [1]/build/generatedX/Hand.java')[1]).toBe('false');
        expect(generated('/work/my-app ü [1]/build/generated/Api.java')[1]).toBe('false');
      });

      it('joins the pattern the project declared', () => {
        const [flags = '', matches] = generated('/work/legacy/Old.java', [
          '-XepExcludedPaths:.*/legacy/.*',
        ]);

        expect(matches).toBe('true');
        expect(flags.match(/-XepExcludedPaths:/gu)).toHaveLength(1);
      });
    });

    it('leaves out the sources that annotation processors write during its own compile', () => {
      const output = path.join(work, 'errorprone', 'generated', 'main');

      expect(probe(['processed', output, `${output}/slice-1/demo/jmh_generated/Bench.java`])).toBe(
        'true',
      );
      expect(probe(['processed', output, `${work}/src/main/java/demo/Bench.java`])).toBe('false');
    });

    it('gives each parallel job its own class and generated-source folder', () => {
      const classes = path.join(work, 'own', 'classes');
      const generated = path.join(work, 'own', 'generated');

      expect(probe(['own', 'slice-2', '-d', classes, '-s', generated, '-proc:full'])).toBe(
        `-d ${classes}/slice-2 -s ${generated}/slice-2 -proc:full`,
      );
      expect(existsSync(path.join(classes, 'slice-2'))).toBe(true);
    });

    it('splits the sources into one slice per worker, keeping 40 files or more in each', () => {
      const files = sources(100);
      const sizes = (workers: number): number[] =>
        probe(['slices', ...files], [`-Dnitpicker.errorprone.workers=${String(workers)}`])
          .trim()
          .split('\n')
          .map(Number);

      expect(sizes(1)).toEqual([100]);
      expect(sizes(2)).toEqual([50, 50]);
      expect(sizes(8)).toEqual([50, 50]);
    });

    it('keeps a module compile in one slice', () => {
      const files = sources(100);
      const descriptor = path.join(path.dirname(files[0] ?? ''), 'module-info.java');
      writeFileSync(descriptor, 'module shop {}');

      expect(
        probe(['slices', descriptor, ...files], ['-Dnitpicker.errorprone.workers=4']).trim(),
      ).toBe('101');
    });

    it('names the whole source set of a narrowed run, for the compile that falls back to all of it', () => {
      expect(probe(['whole', '--narrowed', '--whole-source=A.java', '--whole-source=B.java'])).toBe(
        '[A.java, B.java]',
      );
      expect(probe(['whole', '--whole-source=A.java'])).toBe('[]');
    });

    it('puts the Error Prone jars Gradle passes first on the processor path', () => {
      const sep = path.delimiter;
      expect(probe(['tools', `ep${sep}na`, '-d', 'out', '-processorpath', 'lombok'])).toBe(
        `[-d, out, -processorpath, ep${sep}na${sep}lombok]`,
      );
      expect(probe(['tools', 'ep', '-processorpath', ''])).toBe('[-processorpath, ep]');
      expect(probe(['tools', 'ep', '-d', 'out'])).toBe('[-processorpath, ep, -d, out]');
      expect(probe(['tools', '', '-processorpath', 'lombok'])).toBe('[-processorpath, lombok]');
    });

    it('keeps javac from compiling sources found on the class path', () => {
      expect(probe(['options', '-classpath', work])).toBe(`[-classpath, ${work}, -sourcepath, ]`);
    });

    it('leaves the source path alone for a module, whose sources must stay on it', () => {
      expect(probe(['modular', '-classpath', work])).toBe(`[-classpath, ${work}]`);
    });

    it('stops at the deadline with an empty report and the reason Error Prone was skipped', () => {
      const report = path.join(work, 'deadline', 'errorprone.json');
      const argumentsFile = path.join(work, 'deadline', 'arguments');
      mkdirSync(path.dirname(report), { recursive: true });
      writeFileSync(argumentsFile, ['-classpath', work, '--sources', ...sources(1)].join('\n'));

      const run = spawnSync(
        'java',
        [
          '-Dnitpicker.errorprone.deadline=1',
          ...['-cp', work, REPORT_PROGRAM, report, CHECKS_FILE, argumentsFile],
        ],
        { encoding: 'utf8', timeout: JAVA_TIMEOUT_MS },
      );

      expect(run.status, run.stderr).toBe(0);
      expect(readFileSync(report, 'utf8')).toBe('[]\n');
      expect(readFileSync(path.join(path.dirname(report), 'errorprone-skipped.txt'), 'utf8')).toBe(
        'it was stopped after 1 minute, at the time limit of the run; ' +
          'NITPICKER_MAVEN_TIMEOUT_MINUTES or NITPICKER_GRADLE_TIMEOUT_MINUTES give it more time\n',
      );
    });
  },
);
