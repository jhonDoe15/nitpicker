import { createHash } from 'node:crypto';
import {
  fstatSync,
  mkdirSync,
  readFileSync,
  renameSync,
  type Stats,
  statSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { entryText, withHandle } from '../../../../shared/archives/zip-entries.mts';
import { zipEntryOf } from '../../../../shared/archives/zip-entry.mts';
import {
  entriesOf,
  fileDirectory,
  type ZipEntry,
  zipDirectory,
  zipEntryText,
} from '../../../../shared/archives/zip-format.mts';
import { attempt, valueOr } from '../../../../shared/values/attempt/attempt.mts';
import { fieldOf, fieldsOf, isText, listOf } from '../../../../shared/values/readers.mts';

export const PROCESSOR_SERVICE = 'META-INF/services/javax.annotation.processing.Processor';
export const CHECKER_SERVICE = 'META-INF/services/com.google.errorprone.bugpatterns.BugChecker';
const IMMUTABLE_CLASS = 'com/google/errorprone/annotations/Immutable.class';
const SERVICES: readonly string[] = [PROCESSOR_SERVICE, CHECKER_SERVICE];
const MARKERS: readonly string[] = [...SERVICES, IMMUTABLE_CLASS];
const MANIFEST = 'META-INF/MANIFEST.MF';
const MANIFEST_FACT = /^(?:Lombok-Version|Automatic-Module-Name):/u;
const AUTOMATIC_MODULE = /^Automatic-Module-Name:/mu;
const MODULE_INFO = 'module-info.class';
const VERSIONED_MODULE_INFO = /^META-INF\/versions\/\d+\/module-info\.class$/u;
const LINE_END = /\r\n|\r|\n/u;
const DIGEST = 'sha256';
const FACTS_FOLDER = 'jar-facts';
const KEY_LENGTH = 32;

/**
 * What the Java steps ask about a class path archive, read from it once: which of the probed entries it holds, the
 * text of its processor and checker service files, its manifest's `Lombok-Version` and `Automatic-Module-Name` lines,
 * whether it holds a `module-info.class`, and the digest the lint fingerprint uses.
 */
export type JarFacts = {
  readonly holds: readonly string[];
  readonly services: Readonly<Record<string, string>>;
  readonly manifest: string;
  readonly moduleInfo: boolean;
  readonly digest: string;
};

type Archive = {
  readonly entries: readonly ZipEntry[];
  readonly text: (entry: ZipEntry) => string;
  readonly digest: string;
};

const remembered = new Map<string, JarFacts>();

function isModuleInfo(name: string): boolean {
  return name === MODULE_INFO || VERSIONED_MODULE_INFO.test(name);
}

function factsOf({ entries, text, digest }: Archive): JarFacts {
  const textOf = (name: string): string | undefined => {
    const found = entries.find((entry) => entry.name === name);
    return found === undefined ? undefined : text(found);
  };
  const names = new Set(entries.map((entry) => entry.name));
  return {
    holds: MARKERS.filter((name) => names.has(name)),
    services: Object.fromEntries(
      SERVICES.flatMap((name): [string, string][] => {
        const service = textOf(name);
        return service === undefined ? [] : [[name, service]];
      }),
    ),
    manifest: (textOf(MANIFEST) ?? '')
      .split(LINE_END)
      .filter((line) => MANIFEST_FACT.test(line))
      .join('\n'),
    moduleInfo: [...names].some(isModuleInfo),
    digest,
  };
}

function wholeFacts(file: string): JarFacts {
  const buffer = readFileSync(file);
  return factsOf({
    entries: zipDirectory(buffer),
    text: (entry) => zipEntryText(buffer, entry),
    digest: createHash(DIGEST).update(buffer).digest('hex'),
  });
}

function readFacts(file: string): JarFacts {
  return withHandle(file, (handle) => {
    const { size } = fstatSync(handle);
    const directory = fileDirectory(handle, size);
    if (directory === 'zip64') {
      return wholeFacts(file);
    }
    return factsOf({
      entries: entriesOf(directory),
      text: (entry) => entryText(handle, entry),
      digest: createHash(DIGEST)
        .update(`zip ${String(size)}\0`)
        .update(directory.bytes)
        .digest('hex'),
    });
  });
}

function sharedDirectory(): string | undefined {
  const directory = process.env[SHARED_BUILD_DIRECTORY_ENVIRONMENT];
  return directory === undefined || directory === '' ? undefined : directory;
}

function factsFile(directory: string, file: string, { size, mtimeMs }: Stats): string {
  const key = createHash(DIGEST)
    .update(JSON.stringify([path.resolve(file), size, mtimeMs]))
    .digest('hex')
    .slice(0, KEY_LENGTH);
  return path.join(directory, FACTS_FOLDER, `${key}.json`);
}

function factsFrom(value: unknown): JarFacts | undefined {
  const listed = listOf(fieldOf(value, 'holds'));
  const holds = listed.filter(isText);
  const services = Object.entries(fieldsOf(fieldOf(value, 'services')));
  const texts = services.flatMap(([name, text]): [string, string][] =>
    isText(text) ? [[name, text]] : [],
  );
  const manifest = fieldOf(value, 'manifest');
  const moduleInfo = fieldOf(value, 'moduleInfo');
  const digest = fieldOf(value, 'digest');
  if (
    holds.length !== listed.length ||
    texts.length !== services.length ||
    !isText(manifest) ||
    typeof moduleInfo !== 'boolean' ||
    !isText(digest)
  ) {
    return undefined;
  }
  return { holds, services: Object.fromEntries(texts), manifest, moduleInfo, digest };
}

function storedFacts(stored: string): JarFacts | undefined {
  return factsFrom(valueOr((): unknown => JSON.parse(readFileSync(stored, 'utf8')), undefined));
}

function storeFacts(stored: string, facts: JarFacts): void {
  attempt(() => {
    mkdirSync(path.dirname(stored), { recursive: true });
    const staging = `${stored}.${String(process.pid)}.tmp`;
    writeFileSync(staging, JSON.stringify(facts));
    renameSync(staging, stored);
  });
}

/**
 * The facts of an archive file, kept for the whole build in the shared build directory, so every step and module of
 * every process reads a jar once. The key is the file's absolute path, size and modification time. Outside a build
 * (no shared build directory), for a path that is not a file and for an archive it cannot read, it answers undefined
 * and the caller reads the file itself, as it would without the cache.
 */
export function jarFacts(file: string): JarFacts | undefined {
  const directory = sharedDirectory();
  const stats = valueOr(() => statSync(file, { throwIfNoEntry: false }), undefined);
  if (directory === undefined || stats === undefined || !stats.isFile()) {
    return undefined;
  }
  const stored = factsFile(directory, file, stats);
  const known = remembered.get(stored) ?? storedFacts(stored);
  if (known !== undefined) {
    remembered.set(stored, known);
    return known;
  }
  const read = attempt(() => readFacts(file));
  if (!read.ok) {
    return undefined;
  }
  storeFacts(stored, read.value);
  remembered.set(stored, read.value);
  return read.value;
}

/** Whether the archive holds `name`, or undefined when `name` is not one of the entries the facts record. */
export function factHolds(facts: JarFacts, name: string): boolean | undefined {
  return MARKERS.includes(name) ? facts.holds.includes(name) : undefined;
}

/** The text of a service file the facts record, undefined when the archive has none. */
export function serviceText(facts: JarFacts, service: string): string | undefined {
  return Object.hasOwn(facts.services, service) ? facts.services[service] : undefined;
}

/** The text of a service file in an archive: from the build's facts, else read from the archive, which may throw. */
export function archiveService(file: string, service: string): string | undefined {
  const facts = SERVICES.includes(service) ? jarFacts(file) : undefined;
  return facts === undefined ? zipEntryOf(file, service) : serviceText(facts, service);
}

/** Whether the archive is a Java module: it holds a `module-info.class` or names an automatic module. */
export function factsJavaModule(facts: JarFacts): boolean {
  return facts.moduleInfo || AUTOMATIC_MODULE.test(facts.manifest);
}
