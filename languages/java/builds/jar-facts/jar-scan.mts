import { readZipOrFailure } from '../../../../shared/archives/zip-entries.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { messageOf } from '../../../../shared/values/readers.mts';

export const PROCESSOR_SERVICE = 'META-INF/services/javax.annotation.processing.Processor';
export const CHECKER_SERVICE = 'META-INF/services/com.google.errorprone.bugpatterns.BugChecker';
export const IMMUTABLE_CLASS = 'com/google/errorprone/annotations/Immutable.class';
export const PROBED_NAMES = [PROCESSOR_SERVICE, CHECKER_SERVICE, IMMUTABLE_CLASS] as const;

export type ProbedName = (typeof PROBED_NAMES)[number];

export type Fact<Value> = { readonly value: Value } | { readonly failed: string };

export type JarScan = {
  readonly holds: readonly ProbedName[];
  readonly javaModule: Fact<boolean>;
  readonly lombokVersion: Fact<string | undefined>;
  readonly lombokVersionExact: Fact<string | undefined>;
  readonly processors: Fact<string | undefined>;
  readonly checkers: Fact<string | undefined>;
};

export type JarRead =
  | { readonly kind: 'scan'; readonly scan: JarScan }
  | { readonly kind: 'unreadable'; readonly error: unknown };

export type ZipOpener = typeof readZipOrFailure;

type Archive = {
  readonly names: ReadonlySet<string>;
  text(name: string): string | undefined;
};

const MANIFEST = 'META-INF/MANIFEST.MF';
const MODULE_INFO = 'module-info.class';
const VERSIONED_MODULE_INFO = /^META-INF\/versions\/\d+\/module-info\.class$/u;
const AUTOMATIC_MODULE = /^Automatic-Module-Name:/mu;
const LOMBOK_VERSION = /^Lombok-Version:\s*(\S+)/mu;
const LOMBOK_VERSION_EXACT = /^Lombok-Version:\s*(\S+)\s*$/mu;

function factOf<Value>(read: () => Value): Fact<Value> {
  const result = attempt(read);
  return result.ok ? { value: result.value } : { failed: messageOf(result.error) };
}

function textFact(jar: Archive, name: string): Fact<string | undefined> {
  return factOf(() => (jar.names.has(name) ? jar.text(name) : undefined));
}

function derived<Value>(
  manifest: Fact<string | undefined>,
  from: (text: string) => Value,
): Fact<Value> {
  return 'failed' in manifest ? manifest : { value: from(manifest.value ?? '') };
}

function javaModuleOf(jar: Archive, manifest: Fact<string | undefined>): Fact<boolean> {
  if (jar.names.has(MODULE_INFO)) {
    return { value: true };
  }
  const named = derived(manifest, (text) => AUTOMATIC_MODULE.test(text));
  if ('failed' in named || named.value) {
    return named;
  }
  return { value: [...jar.names].some((name) => VERSIONED_MODULE_INFO.test(name)) };
}

function archiveScan(jar: Archive): JarScan {
  const manifest = textFact(jar, MANIFEST);
  return {
    holds: PROBED_NAMES.filter((name) => jar.names.has(name)),
    javaModule: javaModuleOf(jar, manifest),
    lombokVersion: derived(manifest, (text) => LOMBOK_VERSION.exec(text)?.[1]),
    lombokVersionExact: derived(manifest, (text) => LOMBOK_VERSION_EXACT.exec(text)?.[1]),
    processors: textFact(jar, PROCESSOR_SERVICE),
    checkers: textFact(jar, CHECKER_SERVICE),
  };
}

export function factOrThrow<Value>(fact: Fact<Value>): Value {
  if ('failed' in fact) {
    throw new Error(fact.failed);
  }
  return fact.value;
}

export function scanOrThrow(read: JarRead): JarScan {
  if (read.kind === 'scan') {
    return read.scan;
  }
  throw read.error instanceof Error ? read.error : new Error(String(read.error));
}

export function scanJar(file: string, open: ZipOpener = readZipOrFailure): JarRead {
  const opened = open(file);
  return opened.kind === 'zip'
    ? { kind: 'scan', scan: archiveScan(opened.zip) }
    : { kind: 'unreadable', error: opened.error };
}
