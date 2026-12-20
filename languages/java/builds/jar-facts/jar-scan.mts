import { readZipOrFailure } from '../../../../shared/archives/zip-entries.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';

export const PROCESSOR_SERVICE = 'META-INF/services/javax.annotation.processing.Processor';
export const CHECKER_SERVICE = 'META-INF/services/com.google.errorprone.bugpatterns.BugChecker';
export const IMMUTABLE_CLASS = 'com/google/errorprone/annotations/Immutable.class';
export const PROBED_NAMES = [PROCESSOR_SERVICE, CHECKER_SERVICE, IMMUTABLE_CLASS] as const;

export type ProbedName = (typeof PROBED_NAMES)[number];

export type JarScan = {
  readonly holds: readonly ProbedName[];
  readonly javaModule: boolean;
  readonly manifest: string;
  readonly processors: string | undefined;
  readonly checkers: string | undefined;
};

export type JarRead =
  | { readonly kind: 'scan'; readonly scan: JarScan }
  | { readonly kind: 'unreadable'; readonly error: unknown };

export type ZipOpener = typeof readZipOrFailure;

const MANIFEST = 'META-INF/MANIFEST.MF';
const MODULE_INFO = 'module-info.class';
const VERSIONED_MODULE_INFO = /^META-INF\/versions\/\d+\/module-info\.class$/u;
const MANIFEST_FACT = /^(?:Lombok-Version|Automatic-Module-Name):/u;
const AUTOMATIC_MODULE = /^Automatic-Module-Name:/mu;
const LINE_END = /\r\n|\r|\n/u;

function manifestFacts(text: string | undefined): string {
  return (text ?? '')
    .split(LINE_END)
    .filter((line) => MANIFEST_FACT.test(line))
    .join('\n');
}

function scanOf(jar: {
  readonly names: ReadonlySet<string>;
  text(name: string): string | undefined;
}): JarScan {
  const manifest = manifestFacts(jar.text(MANIFEST));
  return {
    holds: PROBED_NAMES.filter((name) => jar.names.has(name)),
    javaModule:
      jar.names.has(MODULE_INFO) ||
      AUTOMATIC_MODULE.test(manifest) ||
      [...jar.names].some((name) => VERSIONED_MODULE_INFO.test(name)),
    manifest,
    processors: jar.names.has(PROCESSOR_SERVICE) ? jar.text(PROCESSOR_SERVICE) : undefined,
    checkers: jar.names.has(CHECKER_SERVICE) ? jar.text(CHECKER_SERVICE) : undefined,
  };
}

export function scanOrThrow(read: JarRead): JarScan {
  if (read.kind === 'scan') {
    return read.scan;
  }
  throw read.error instanceof Error ? read.error : new Error(String(read.error));
}

export function scanJar(file: string, open: ZipOpener = readZipOrFailure): JarRead {
  const opened = open(file);
  if (opened.kind !== 'zip') {
    return { kind: 'unreadable', error: opened.error };
  }
  const scanned = attempt(() => scanOf(opened.zip));
  return scanned.ok
    ? { kind: 'scan', scan: scanned.value }
    : { kind: 'unreadable', error: scanned.error };
}
