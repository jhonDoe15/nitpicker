import { existsSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { readZipOrFailure } from '../../../../shared/archives/zip-entries.mts';
import { entriesRunProcessors } from '../spotbugs/processors/processor-entries.mts';
import { jarFacts } from '../jar-facts/jar-facts.mts';

const OUTPUT_ARGUMENTS = 2;

export type ArgumentSet = {
  readonly head: readonly string[];
  readonly sources: readonly string[];
};

const SOURCES = '--sources';
const PROJECT_FLAG = '--errorprone-flag=';
const PROJECT_ARG = '--project-arg=';
const OWN_CLASSES = '--own-classes=';
const GENERATED_ROOT = '--generated-root=';
const RELEASE = '--release=';
const SOURCE = '--source=';
const MANIFEST = 'META-INF/MANIFEST.MF';
const LOMBOK_VERSION = /^Lombok-Version:\s*(\S+)\s*$/mu;
const JDK_MODULE = /^--(?:add-exports|patch-module)=(?:java|jdk)\./u;
const PAIRED = ['--add-exports', '--patch-module'];

export function argumentSetOf(text: string): ArgumentSet {
  const lines = text.split('\n');
  const separator = lines.indexOf(SOURCES);
  return separator === -1
    ? { head: lines.filter((line) => line !== ''), sources: [] }
    : { head: lines.slice(0, separator), sources: lines.slice(separator + 1).filter(Boolean) };
}

export function valuesAfter(head: readonly string[], prefix: string): string[] {
  return head.filter((line) => line.startsWith(prefix)).map((line) => line.slice(prefix.length));
}

function entriesOf(value: string | undefined): string[] {
  return (value ?? '').split(path.delimiter).filter(Boolean);
}

function optionOf(head: readonly string[], flag: string): string | undefined {
  const at = head.indexOf(flag);
  return at === -1 ? undefined : head[at + 1];
}

export function encodingOf(head: readonly string[]): string | undefined {
  return optionOf(head, '-encoding');
}

export function projectFlags(head: readonly string[]): string[] {
  return valuesAfter(head, PROJECT_FLAG);
}

/** The project's own compiler arguments, as the build passed them to javac. */
export function projectArguments(head: readonly string[]): string[] {
  return valuesAfter(head, PROJECT_ARG);
}

/**
 * Whether the compile runs Error Prone in its Android mode: only the javac option `-XDandroidCompatible=true` turns it
 * on there (applying the Android Gradle plugin does not), so the engine follows that option to stay exact.
 */
export function androidCompatible(head: readonly string[]): boolean {
  return projectArguments(head).some(
    (argument) => argument.toLowerCase() === '-xdandroidcompatible=true',
  );
}

export function ownClasses(head: readonly string[]): string[] {
  return valuesAfter(head, OWN_CLASSES).flatMap(entriesOf);
}

export function lookupEntries(head: readonly string[]): string[] {
  return [...entriesOf(optionOf(head, '-classpath')), ...ownClasses(head)];
}

export function modulePathEntries(head: readonly string[]): string[] {
  return entriesOf(optionOf(head, '--module-path'));
}

export function generatedRoots(head: readonly string[]): string[] {
  return head.includes('--skip-generated') ? valuesAfter(head, GENERATED_ROOT) : [];
}

export function releaseOf(head: readonly string[]): string | undefined {
  const [release] = valuesAfter(head, RELEASE);
  const projectArguments = valuesAfter(head, PROJECT_ARG);
  const patchesJdk = projectArguments.some((argument, index) =>
    JDK_MODULE.test(
      PAIRED.includes(argument) ? `${argument}=${projectArguments[index + 1] ?? ''}` : argument,
    ),
  );
  return patchesJdk ? undefined : release;
}

/** The language level javac reads the sources at when no `--release` reaches the engine: `--release`, else `--source`. */
export function sourceLevelOf(head: readonly string[]): string | undefined {
  const [release] = valuesAfter(head, RELEASE);
  const [source] = valuesAfter(head, SOURCE);
  return release ?? source;
}

/** The engine's `--release` or `--source` arguments for the level the compiler arguments name. */
export function levelArguments(head: readonly string[]): string[] {
  const release = releaseOf(head);
  if (release !== undefined) {
    return ['--release', release];
  }
  const source = sourceLevelOf(head);
  return source === undefined ? [] : ['--source', source];
}

/** The `-processorpath` entries of the compile. */
export function processorPathEntries(head: readonly string[]): string[] {
  return entriesOf(optionOf(head, '-processorpath'));
}

export function runsProcessors(head: readonly string[]): boolean {
  return entriesRunProcessors(processorPathEntries(head));
}

function manifestOf(entry: string): string | undefined {
  const read = readZipOrFailure(entry);
  return read.kind === 'zip' ? read.zip.text(MANIFEST) : undefined;
}

function lombokVersionIn(entry: string): string | undefined {
  if (!existsSync(entry) || statSync(entry).isDirectory()) {
    return undefined;
  }
  return LOMBOK_VERSION.exec(jarFacts(entry)?.manifest ?? manifestOf(entry) ?? '')?.[1];
}

export function lombokVersions(head: readonly string[]): string[] {
  return entriesOf(optionOf(head, '-processorpath')).flatMap(
    (entry) => lombokVersionIn(entry) ?? [],
  );
}

/** Whether the source set runs Lombok on its processor path. */
export function runsLombok(head: readonly string[]): boolean {
  return lombokVersions(head).length > 0;
}

function packagesIn(root: string): string[] {
  return readdirSync(root, { recursive: true, withFileTypes: true })
    .filter((entry) => !entry.isDirectory() && entry.name.endsWith('.class'))
    .filter((entry) => entry.parentPath !== root)
    .map((entry) => path.relative(root, entry.parentPath).split(path.sep).join('.'));
}

export function ownPackages(classDirectories: readonly string[]): string[] {
  const found = classDirectories
    .filter((root) => existsSync(root) && statSync(root).isDirectory())
    .flatMap(packagesIn);
  const sorted = [...new Set(found)].toSorted();
  return sorted.filter((name) => !sorted.some((other) => name.startsWith(`${other}.`)));
}

export function withProjectFlags(text: string, flags: readonly string[]): string {
  const lines = text.split('\n');
  const separator = lines.indexOf(SOURCES);
  const added = flags.map((flag) => `${PROJECT_FLAG}${flag}`);
  return [...lines.slice(0, separator), ...added, ...lines.slice(separator)].join('\n');
}

export function writeRunFile(
  file: string,
  checks: readonly string[],
  remaining: readonly string[],
): string {
  const runFile = `${file}.engine-run.json`;
  writeFileSync(
    runFile,
    JSON.stringify({
      'errorprone-only': checks.join(','),
      'errorprone-may-report': remaining.join(','),
    }),
  );
  return runFile;
}

export function withSettings(listed: readonly string[], settings: readonly string[]): string[] {
  const split = listed.length - OUTPUT_ARGUMENTS;
  return [...listed.slice(0, split), ...settings, ...listed.slice(split)];
}
