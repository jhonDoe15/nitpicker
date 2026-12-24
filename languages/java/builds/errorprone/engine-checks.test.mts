import { lombokOff } from './options/runner-levels.mts';
import { immutableInReach } from './skip/runner-checks.mts';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import {
  argumentSetOf,
  generatedRoots,
  lombokVersions,
  lookupEntries,
  modulePathEntries,
  ownPackages,
  releaseOf,
  sourceLevelOf,
  withProjectFlags,
  type ArgumentSet,
} from './engine-arguments.mts';
import CHECKS from '../../gradle/errorprone/checks.json' with { type: 'json' };
import { ENGINE_CHECKS, engineChecksFor, NULL_AWAY, wholeReason } from './engine-checks.mts';
import { lombokTested } from '../spotbugs/processors/processor-whole.mts';
import { remainingChecks } from './skip/source-set-plan.mts';

const REPOSITORY = path.resolve(import.meta.dirname, '../../../..');
const IMMUTABLE = 'Immutable';
const IMMUTABLE_NAMED = [IMMUTABLE, 'ImmutableAnnotationChecker', 'ImmutableEnumChecker'];
const REQUIRE_MARKING = 'RequireExplicitNullMarking';
const ANNOTATION_LOCATION = 'JSpecifyUnrecognizedAnnotationLocation';
const QUIET = [REQUIRE_MARKING, ANNOTATION_LOCATION];
const IN_REACH = ENGINE_CHECKS.filter(
  (check) => !(IMMUTABLE_NAMED.includes(check) || QUIET.includes(check)),
);
const WITHOUT_NULL_AWAY = IN_REACH.filter((check) => check !== NULL_AWAY);
const ON_TESTS = WITHOUT_NULL_AWAY.filter((check) => !CHECKS.testOff.includes(check));
const projectWith = useTempProjects('nitpicker-errorprone-checks-');

function classesIn(...packages: readonly string[]): string {
  const root = projectWith({});
  for (const name of packages) {
    const directory = path.join(root, 'classes', ...name.split('.'));
    mkdirSync(directory, { recursive: true });
    writeFileSync(path.join(directory, 'A.class'), '');
  }
  return path.join(root, 'classes');
}

function setOf(head: readonly string[]): ArgumentSet {
  return { head, sources: [] };
}

function headWith(own: string, ...lines: readonly string[]): string[] {
  return ['-d', '/out', '-processorpath', '', `--own-classes=${own}`, ...lines];
}

function flaggedChecks(own: string, flags: readonly string[]): readonly string[] {
  return engineChecksFor(setOf(headWith(own, ...flags.map((flag) => `--errorprone-flag=${flag}`))))
    .checks;
}

describe('engineChecksFor', () => {
  it('runs the engine checks on main sources, NullAway on own packages, Immutable ones only in reach', () => {
    const own = classesIn('demo.api', 'demo.api.inner', 'other');

    expect(engineChecksFor(setOf(headWith(own)))).toStrictEqual({
      checks: IN_REACH,
      packages: ['demo.api', 'other'],
    });
  });

  it('leaves the checks meant for production code, SystemOut among them, off test sources', () => {
    const own = classesIn('demo');

    expect(IN_REACH.filter((check) => !ON_TESTS.includes(check))).toStrictEqual([
      'SystemOut',
      NULL_AWAY,
    ]);
    expect(engineChecksFor(setOf(headWith(own))).checks).toStrictEqual(IN_REACH);
    expect(engineChecksFor(setOf(headWith(own, '--test-only'))).checks).toStrictEqual(ON_TESTS);
  });

  it('runs the engine checks whatever the encoding of the sources', () => {
    const own = classesIn('demo');

    expect(engineChecksFor(setOf(headWith(own, '-encoding', 'ISO-8859-1'))).checks).toStrictEqual(
      IN_REACH,
    );
  });

  it('runs NullAway on the engine with a module path, not on test sources or without own classes', () => {
    const own = classesIn('demo');

    expect(engineChecksFor(setOf(headWith(own, '--test-only')))).toStrictEqual({
      checks: ON_TESTS,
      packages: [],
    });
    expect(engineChecksFor(setOf(headWith(path.join(own, 'missing')))).checks).toStrictEqual(
      WITHOUT_NULL_AWAY,
    );
    expect(engineChecksFor(setOf(headWith(own, '--module-path', '/lib.jar')))).toStrictEqual({
      checks: IN_REACH,
      packages: ['demo'],
    });
  });

  it('runs RequireExplicitNullMarking on the engine only when the project makes it report', () => {
    const own = classesIn('demo');
    const checksWith = (...flags: readonly string[]): readonly string[] =>
      flaggedChecks(own, flags);

    expect(checksWith(`-Xep:${REQUIRE_MARKING}:WARN`)).toContain(REQUIRE_MARKING);
    expect(checksWith('-XepAllSuggestionsAsWarnings')).toContain(REQUIRE_MARKING);
    expect(checksWith(`-Xep:${REQUIRE_MARKING}:ERROR`)).not.toContain(REQUIRE_MARKING);
    expect(checksWith()).not.toContain(REQUIRE_MARKING);
    expect(remainingChecks(setOf(headWith(own)), checksWith())).not.toContain(REQUIRE_MARKING);
  });

  it('runs JSpecifyUnrecognizedAnnotationLocation on the engine at warning level, not with its option', () => {
    const own = classesIn('demo');
    const checksWith = (...flags: readonly string[]): readonly string[] =>
      flaggedChecks(own, flags);
    const option = `-XepOpt:${ANNOTATION_LOCATION}:CheckLocalVariableRootType=false`;

    expect(checksWith(`-Xep:${ANNOTATION_LOCATION}:WARN`)).toContain(ANNOTATION_LOCATION);
    expect(checksWith('-XepAllSuggestionsAsWarnings')).toContain(ANNOTATION_LOCATION);
    expect(checksWith(`-Xep:${ANNOTATION_LOCATION}:ERROR`)).not.toContain(ANNOTATION_LOCATION);
    expect(checksWith()).not.toContain(ANNOTATION_LOCATION);
    expect(checksWith(`-Xep:${ANNOTATION_LOCATION}:WARN`, option)).toStrictEqual(
      checksWith(`-Xep:${ANNOTATION_LOCATION}:OFF`),
    );
  });

  it('leaves the checks the project turns off or raises to errors off the engine, the last level winning', () => {
    const head = headWith(
      classesIn('demo'),
      ...[
        '-Xep:SystemOut:OFF',
        '-Xep:EmptyCatch:ERROR',
        '-Xep:JavaUtilDate',
        '-Xep:NullAway:ERROR',
      ],
      ...[
        '-Xep:Other:ERROR',
        '-Xep:FallThrough:OFF',
        '-Xep:FallThrough:WARN',
        `-Xep:${IMMUTABLE}:WARN`,
      ],
    ).map((line) => (line.startsWith('-Xep') ? `--errorprone-flag=${line}` : line));
    const leftOut = ['SystemOut', 'EmptyCatch', NULL_AWAY, ...QUIET];

    expect(engineChecksFor(setOf(head))).toStrictEqual({
      checks: ENGINE_CHECKS.filter((check) => !leftOut.includes(check)),
      packages: [],
    });
  });

  it.each([
    [['-Xep:SystemOut:WARN', '-XepDisableAllChecks'], ['UnicodeDirectionalityCharacters']],
    [
      ['-XepDisableAllChecks', '-Xep:SystemOut:WARN'],
      ['SystemOut', 'UnicodeDirectionalityCharacters'],
    ],
  ])('applies %j to the check list as Error Prone does', (flags, checks) => {
    const head = headWith(classesIn('demo'), ...flags.map((flag) => `--errorprone-flag=${flag}`));

    expect(engineChecksFor(setOf(head)).checks).toStrictEqual(checks);
  });

  it('keeps the checks that read a project -XepOpt option on Error Prone', () => {
    const head = headWith(
      classesIn('demo'),
      '--errorprone-flag=-XepOpt:NullAway:ExcludedClasses=demo.A',
      '--errorprone-flag=-XepOpt:IdentifierName:AllowInitialismsInTypeName=true',
      '--errorprone-flag=-XepOpt:RedundantNullCheck:CheckRequireNonNull=true',
    );
    const { checks } = engineChecksFor(setOf(head));

    const readers = [
      NULL_AWAY,
      'IdentifierName',
      'PatternMatchingInstanceof',
      'RedundantNullCheck',
    ];

    expect(checks).toStrictEqual(IN_REACH.filter((check) => !readers.includes(check)));
  });

  it.each([
    '-XepExcludedPaths:(?i).*/generated/.*',
    '-XepOpt:Unknown:Flag=1',
    '-XepPatchChecks:MissingOverride',
    '-XepIgnoreSuppressionAnnotations',
    '-Xep:SystemOut:LOUD',
    '-Xep:UnicodeDirectionalityCharacters:OFF',
  ])('leaves every check to Error Prone when the project passes %s', (flag) => {
    const head = headWith(
      classesIn('demo'),
      '--errorprone-flag=-Xep:SystemOut:WARN',
      `--errorprone-flag=${flag}`,
    );

    expect(engineChecksFor(setOf(head)).checks).toStrictEqual([]);
  });

  it('ports none of the checks Error Prone has off by default, so a project that enables one moves no other check back', () => {
    const own = classesIn('demo');
    const enabled = CHECKS.defaultOff.map((check) => `--errorprone-flag=-Xep:${check}:WARN`);

    expect(CHECKS.defaultOff.filter((check) => ENGINE_CHECKS.includes(check))).toStrictEqual([]);
    expect(engineChecksFor(setOf(headWith(own, ...enabled)))).toStrictEqual(
      engineChecksFor(setOf(headWith(own))),
    );
  });

  it('keeps the checks on the engine when an annotation processor other than Lombok runs', () => {
    const own = classesIn('demo');
    const processor = path.join(path.dirname(own), 'processor');
    mkdirSync(path.join(processor, 'META-INF/services'), { recursive: true });
    writeFileSync(
      path.join(processor, 'META-INF/services/javax.annotation.processing.Processor'),
      'demo.Processor\n',
    );
    const head = [
      ...['-processorpath', ['/missing.jar', processor].join(path.delimiter)],
      ...[`--own-classes=${own}`, `--processor-output=${own}`],
    ];

    expect(engineChecksFor(setOf(head))).toStrictEqual(
      engineChecksFor(setOf([`--own-classes=${own}`])),
    );
    expect(wholeReason(setOf(head))).toBeUndefined();
  });

  describe('with Lombok', () => {
    const jarWith = (root: string, name: string, files: Record<string, string>): string => {
      const jar = path.join(root, name);
      writeFileSync(jar, zipOf(files));
      return jar;
    };
    const lombokJar = (root: string, version: string): string =>
      jarWith(root, `lombok-${version}.jar`, {
        'META-INF/MANIFEST.MF': `Manifest-Version: 1.0\r\nLombok-Version: ${version}\r\n`,
        'META-INF/services/javax.annotation.processing.Processor':
          'lombok.launch.AnnotationProcessorHider$AnnotationProcessor\n',
      });
    const processorJar = (root: string, name: string, processor: string): string =>
      jarWith(root, name, {
        'META-INF/services/javax.annotation.processing.Processor': `${processor}\n`,
      });
    const lombokSet = (...jars: readonly string[]): ArgumentSet => {
      const own = classesIn('demo');
      const output = path.join(path.dirname(own), 'generated');
      mkdirSync(output);
      return setOf([
        ...['-processorpath', jars.join(path.delimiter)],
        ...[`--own-classes=${own}`, `--processor-output=${output}`],
      ]);
    };

    it('names a version outside the compared range as the reason to stay on Error Prone', () => {
      const root = projectWith({});
      const older = [
        '-processorpath',
        [lombokJar(root, '1.18.28'), '/missing.jar'].join(path.delimiter),
      ];

      expect(lombokVersions(older)).toStrictEqual(['1.18.28']);
      expect(lombokVersions(['-processorpath', root])).toStrictEqual([]);
      writeFileSync(path.join(root, 'broken.jar'), 'not a zip');
      expect(lombokVersions(['-processorpath', path.join(root, 'broken.jar')])).toStrictEqual([]);
      expect(wholeReason({ head: older, sources: [] })).toBe(
        'it runs Lombok 1.18.28, outside the versions compared with Error Prone (1.18.30 to 1.18.48)',
      );
      expect(['1.18.30', '1.18.38', '1.18.48'].map(lombokTested)).toStrictEqual([true, true, true]);
      expect(['1.18.28', '1.18.50', '1.20.0', '1.18'].map(lombokTested)).toStrictEqual([
        false,
        false,
        false,
        false,
      ]);
    });

    it('moves the checks of a tested version, NullAway among them', () => {
      const set = lombokSet(lombokJar(projectWith({}), '1.18.46'));

      expect(wholeReason(set)).toBeUndefined();
      expect(engineChecksFor(set)).toStrictEqual({ checks: IN_REACH, packages: ['demo'] });
    });

    it('keeps the source set whole next to a processor that may rewrite classes', () => {
      const root = projectWith({});
      const set = lombokSet(
        lombokJar(root, '1.18.46'),
        processorJar(root, 'rewriter.jar', 'com.example.Rewriter'),
      );

      expect(wholeReason(set)).toBe(
        'it runs Lombok next to an annotation processor that may rewrite classes',
      );
      expect(engineChecksFor(set).checks).toStrictEqual([]);
    });

    it('moves the checks next to a processor that only writes files', () => {
      const root = projectWith({});
      const set = lombokSet(
        lombokJar(root, '1.18.46'),
        processorJar(root, 'mapstruct.jar', 'org.mapstruct.ap.MappingProcessor'),
      );

      expect(wholeReason(set)).toBeUndefined();
      expect(engineChecksFor(set).checks).toStrictEqual(IN_REACH);
    });

    it('keeps the source set whole under a lombok.config that does not mark what Lombok writes', () => {
      const root = projectWith({
        'src/lombok.config': 'lombok.addLombokGeneratedAnnotation = false\n',
        'src/A.java': 'class A {}',
      });
      const set = lombokSet(lombokJar(root, '1.18.46'));

      expect(wholeReason({ ...set, sources: [path.join(root, 'src/A.java')] })).toBe(
        'it runs Lombok under a lombok.config that does not mark what Lombok writes',
      );
    });
  });

  it('moves only checks the engine has and Java runs enable', () => {
    const read = (file: string): unknown =>
      parseJson(readFileSync(path.join(REPOSITORY, file), 'utf8'));
    const checks = read('languages/java/gradle/errorprone/checks.json');
    const ported = textsOf(read('engine/parity/errorprone/ported.json'));
    const disabled = textsOf(fieldOf(checks, 'disable'));

    expect(
      ENGINE_CHECKS.filter((check) => check !== NULL_AWAY).filter(
        (check) => !ported.includes(check),
      ),
    ).toStrictEqual([]);
    expect(ENGINE_CHECKS.filter((check) => disabled.includes(check))).toStrictEqual([]);
  });

  it('moves the checks with class exemptions, Lombok grouping and the one Error Prone cannot switch off', () => {
    expect(
      [
        'IdentifierName',
        'MissingBraces',
        'UnicodeDirectionalityCharacters',
        'HardCodedSdCardPath',
        'UnnecessaryMethodReference',
        'ReferenceEquality',
        'BadInstanceof',
      ].filter((check) => !ENGINE_CHECKS.includes(check)),
    ).toStrictEqual([]);
    expect(ENGINE_CHECKS.filter((check) => check === 'UnnecessaryMethodReference')).toHaveLength(1);
  });
});

describe('the arguments file', () => {
  const text = [
    ...[
      '-d',
      '/out',
      '--module-path',
      '/m.jar',
      '-classpath',
      ['/a.jar', '/b'].join(path.delimiter),
    ],
    ...['--own-classes=/own', '--release=17', '--skip-generated', '--generated-root=/gen'],
    ...['--sources', '/src/A.java', '/src/B.java', ''],
  ].join('\n');

  it('gives the sources, the class and module lookup, the release and the generated roots', () => {
    const { head, sources } = argumentSetOf(text);

    expect(sources).toStrictEqual(['/src/A.java', '/src/B.java']);
    expect(lookupEntries(head)).toStrictEqual(['/a.jar', '/b', '/own']);
    expect(modulePathEntries(head)).toStrictEqual(['/m.jar']);
    expect(releaseOf(head)).toBe('17');
    expect(generatedRoots(head)).toStrictEqual(['/gen']);
    expect(generatedRoots(head.filter((line) => line !== '--skip-generated'))).toStrictEqual([]);
  });

  it('has no release when the project patches a JDK module, as the Error Prone run then compiles', () => {
    const { head } = argumentSetOf(text);
    const exported = [
      '--project-arg=--add-exports',
      '--project-arg=java.base/sun.misc=ALL-UNNAMED',
    ];

    expect(releaseOf([...head, ...exported])).toBeUndefined();
    expect(releaseOf([...head, '--project-arg=--add-exports=demo/demo.api=ALL-UNNAMED'])).toBe(
      '17',
    );
  });

  it('gives the language level from the release, else from the source option', () => {
    const { head } = argumentSetOf(text);
    const sourceOnly = head.filter((line) => !line.startsWith('--release='));

    expect(sourceLevelOf(head)).toBe('17');
    expect(sourceLevelOf([...sourceOnly, '--source=11'])).toBe('11');
    expect(sourceLevelOf(sourceOnly)).toBeUndefined();
  });

  it('adds project flags before the sources', () => {
    expect(withProjectFlags('-d\n/out\n--sources\n/A.java\n', ['-Xep:SystemOut:OFF'])).toBe(
      '-d\n/out\n--errorprone-flag=-Xep:SystemOut:OFF\n--sources\n/A.java\n',
    );
  });

  it('names the outermost packages that hold classes', () => {
    expect(ownPackages([classesIn('a.b', 'a.b.c', 'a.bc'), '/missing'])).toStrictEqual([
      'a.b',
      'a.bc',
    ]);
  });
});

describe('project check levels Error Prone refuses', () => {
  const refused = setOf(['--errorprone-flag=-Xep:UnicodeDirectionalityCharacters:OFF']);

  it('keep the source set on Error Prone and leave only unknown checks to name', () => {
    expect(wholeReason(refused)).toBe('Error Prone refuses the project check levels');
    expect(remainingChecks(refused, [])).toEqual([]);
    expect(lombokOff(refused.head, false)).toEqual([]);
  });

  it('read a trailing module option without a value as patching no JDK module', () => {
    const head = ['--release=21', '--project-arg=--add-exports'];

    expect(releaseOf(head)).toBe('21');
    expect(immutableInReach(['-classpath'], [])).toBe(false);
  });
});
