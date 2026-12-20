import { createHash } from 'node:crypto';
import {
  cpSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { centralDirectory } from '../../../../shared/archives/zip-entries.mts';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { temporaryRootMaker } from '../../__tests__/temporary-roots.mts';
import { lombokVersions, runsProcessors } from '../errorprone/engine-arguments.mts';
import { hasCheckPlugins, IMMUTABLE, immutableInReach } from '../errorprone/skip/runner-checks.mts';
import { isJavaModule } from '../lint/lint-arguments.mts';
import { lintFingerprint } from '../lint/lint-baseline.mts';
import { javaPlan } from '../lint/test-support/lint-project.mts';
import { archiveLookup } from '../spotbugs/processors/processor-entries.mts';
import { processorKind } from '../spotbugs/spotbugs-lombok.mts';
import { lombokVersionOf } from '../spotbugs/spotbugs-lombok-version.mts';
import {
  archiveService,
  CHECKER_SERVICE,
  factsJavaModule,
  type JarFacts,
  jarFacts,
  PROCESSOR_SERVICE,
  recordsEntry,
  serviceText,
} from './jar-facts.mts';

const temporary = temporaryRootMaker('nitpicker-jar-facts-');
const MANIFEST = 'META-INF/MANIFEST.MF';
const FIXED_TIME = 1_700_000_000;

type Jars = { readonly lombok: string; readonly plugin: string };
type JarVersion = 'first' | 'rewritten';

afterEach(() => {
  vi.unstubAllEnvs();
});

function writeJar(file: string, entries: Readonly<Record<string, string>>): void {
  writeFileSync(file, zipOf(entries));
  utimesSync(file, FIXED_TIME, FIXED_TIME);
}

function lombokEntries(version: JarVersion): Record<string, string> {
  const first = version === 'first';
  return {
    'pad/a': '',
    [MANIFEST]: `Manifest-Version: 1.0\nLombok-Version: ${first ? '1.18.30' : '1.18.32'}\n`,
    'pad/b': '',
    [PROCESSOR_SERVICE]: first ? 'lombok.Processor\n' : 'dagger.Processor\n',
  };
}

function pluginEntries(version: JarVersion): Record<string, string> {
  const first = version === 'first';
  return {
    'pad/a': '',
    [CHECKER_SERVICE]: first ? 'com.example.Check\n' : '#com.example.Chec\n',
    [`com/google/errorprone/annotations/${first ? IMMUTABLE : 'Immutablf'}.class`]: '',
    [first ? 'module-info.class' : 'module-info.clasz']: '',
  };
}

function writeJars(root: string, version: JarVersion): Jars {
  const jars = { lombok: path.join(root, 'lombok.jar'), plugin: path.join(root, 'plugin.jar') };
  writeJar(jars.lombok, lombokEntries(version));
  writeJar(jars.plugin, pluginEntries(version));
  return jars;
}

function moduleAnswers(head: readonly string[], processorPath: readonly string[]): unknown[] {
  return [
    runsProcessors(head),
    lombokVersions(head),
    processorKind(processorPath),
    lombokVersionOf(processorPath),
    hasCheckPlugins(head),
    immutableInReach(head, [], archiveLookup()),
  ];
}

function firstModule({ lombok, plugin }: Jars): unknown[] {
  const processorPath = [lombok, plugin];
  const head = ['-processorpath', processorPath.join(path.delimiter), '-classpath', plugin];
  return [...moduleAnswers(head, processorPath), isJavaModule(plugin)];
}

function secondModule({ lombok, plugin }: Jars): unknown[] {
  const processorPath = [plugin, lombok];
  const head = ['-classpath', plugin, '-processorpath', processorPath.join(path.delimiter)];
  return [...moduleAnswers(head, processorPath), isJavaModule(plugin)];
}

const FIRST_ANSWERS = [true, ['1.18.30'], 'lombok', '1.18.30', true, true, true];
const REWRITTEN_ANSWERS = [true, ['1.18.32'], 'other', '1.18.32', false, false, false];

function inBuild(): string {
  const shared = temporary();
  vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, shared);
  return shared;
}

function storedNames(shared: string): string[] {
  return readdirSync(path.join(shared, 'jar-facts')).toSorted();
}

function storedKinds(shared: string, names: readonly string[]): string[] {
  return names.map((name) => {
    const stored: unknown = JSON.parse(readFileSync(path.join(shared, 'jar-facts', name), 'utf8'));
    return typeof stored;
  });
}

function sha256(...parts: readonly (string | Buffer)[]): string {
  return parts.reduce((hash, part) => hash.update(part), createHash('sha256')).digest('hex');
}

function lintDigest(file: string): string {
  const directory = centralDirectory(file);
  const bytes = directory.kind === 'directory' ? directory.bytes : Buffer.alloc(0);
  return sha256(`zip ${String(statSync(file).size)}\0`, bytes);
}

function factsOf(file: string): JarFacts {
  const facts = jarFacts(file);
  if (facts === undefined) {
    throw new Error(`no facts for ${file}`);
  }
  return facts;
}

describe('jarFacts', () => {
  it('reads each shared jar once for every step of two modules', () => {
    const root = temporary();
    const shared = inBuild();
    const jars = writeJars(root, 'first');
    const sizes = [statSync(jars.lombok).size, statSync(jars.plugin).size];

    const first = firstModule(jars);
    writeJars(root, 'rewritten');
    const second = secondModule(jars);

    expect([statSync(jars.lombok).size, statSync(jars.plugin).size]).toEqual(sizes);
    expect([first, second]).toEqual([FIRST_ANSWERS, FIRST_ANSWERS]);
    expect(storedNames(shared)).toHaveLength(2);
  });

  it('reads the jars as they are now in another build, and without a build', () => {
    const root = temporary();
    inBuild();
    const jars = writeJars(root, 'first');
    firstModule(jars);
    writeJars(root, 'rewritten');
    inBuild();
    const nextBuild = secondModule(jars);
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, '');

    expect([nextBuild, secondModule(jars)]).toEqual([REWRITTEN_ANSWERS, REWRITTEN_ANSWERS]);
  });

  it('serves another process of the same build from the stored facts', () => {
    const root = temporary();
    const shared = inBuild();
    const jars = writeJars(root, 'first');
    firstModule(jars);
    const other = inBuild();
    cpSync(path.join(shared, 'jar-facts'), path.join(other, 'jar-facts'), { recursive: true });
    writeJars(root, 'rewritten');

    expect(secondModule(jars)).toEqual(FIRST_ANSWERS);
  });

  it('reads the jar again when its stored facts are unreadable, and stores them anew', () => {
    const root = temporary();
    const shared = inBuild();
    const jars = writeJars(root, 'first');
    firstModule(jars);
    const names = storedNames(shared);
    const other = inBuild();
    mkdirSync(path.join(other, 'jar-facts'));
    const malformed = JSON.stringify({ services: { [PROCESSOR_SERVICE]: 1 } });
    for (const [index, name] of names.entries()) {
      writeFileSync(path.join(other, 'jar-facts', name), index === 0 ? 'not json' : malformed);
    }
    writeJars(root, 'rewritten');

    expect(secondModule(jars)).toEqual(REWRITTEN_ANSWERS);
    expect(storedNames(other)).toEqual(names);
    expect(storedKinds(other, names)).toEqual(['object', 'object']);
  });

  it('leaves no build, a directory, a missing path and an unreadable archive to the caller', () => {
    const root = temporary();
    const jar = path.join(root, 'plugin.jar');
    writeJar(jar, pluginEntries('first'));
    const broken = path.join(root, 'broken.jar');
    writeFileSync(broken, 'not a zip archive');
    const outside = jarFacts(jar);
    const shared = inBuild();
    const paths = [root, path.join(root, 'absent.jar'), broken];

    expect([outside, ...paths.map((file) => jarFacts(file))]).toEqual([
      undefined,
      undefined,
      undefined,
      undefined,
    ]);
    expect(lombokVersions(['-processorpath', broken])).toEqual([]);
    expect(readdirSync(shared)).toEqual([]);
  });

  it('records the probed entries, service texts, module and the lint digest of the archive', () => {
    const root = temporary();
    inBuild();
    const jar = path.join(root, 'plugin.jar');
    writeJar(jar, pluginEntries('first'));
    const automatic = path.join(root, 'automatic.jar');
    writeJar(automatic, {
      [MANIFEST]: 'Manifest-Version: 1.0\r\nAutomatic-Module-Name: demo.auto\r\n',
    });
    const wide = path.join(root, 'wide.jar');
    writeFileSync(wide, zipOf({ 'a.txt': '' }, { zip64: true }));
    const facts = factsOf(jar);

    expect([
      facts.holds,
      recordsEntry(PROCESSOR_SERVICE),
      recordsEntry('pad/a'),
      serviceText(facts, CHECKER_SERVICE),
      serviceText(facts, PROCESSOR_SERVICE),
      archiveService(jar, CHECKER_SERVICE),
      factsJavaModule(facts),
      facts.digest,
    ]).toEqual([
      [CHECKER_SERVICE, `com/google/errorprone/annotations/${IMMUTABLE}.class`],
      true,
      false,
      'com.example.Check\n',
      undefined,
      'com.example.Check\n',
      true,
      lintDigest(jar),
    ]);
    expect([automatic, wide].map((file) => factsOf(file))).toEqual([
      {
        holds: [],
        services: {},
        manifest: 'Automatic-Module-Name: demo.auto',
        moduleInfo: false,
        digest: lintDigest(automatic),
      },
      {
        holds: [],
        services: {},
        manifest: '',
        moduleInfo: false,
        digest: sha256(readFileSync(wide)),
      },
    ]);
    expect(isJavaModule(automatic)).toBe(true);
  });

  it('gives the lint fingerprint the same jar digest inside a build as outside one', () => {
    const root = temporary();
    const plan = javaPlan(root, { classpath: [writeJars(root, 'first').plugin] });
    const outside = lintFingerprint(plan);
    const shared = inBuild();

    expect([lintFingerprint(plan), lintFingerprint(plan)]).toEqual([outside, outside]);
    expect(storedNames(shared)).toHaveLength(1);
  });
});
