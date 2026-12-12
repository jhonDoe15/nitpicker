import { readFileSync, statSync } from 'node:fs';

type DependencyLine = { readonly line: number; readonly crate: string };

const TABLE_HEADER = /^\s*\[(?<array>\[)?(?<name>[^\]]+)\]\]?\s*$/u;
const DEPENDENCY_TABLE = /(?:^|\.)(?:dev-|build-)?dependencies$/u;
const DOTTED_DEPENDENCY = /(?:^|\.)(?:dev-|build-)?dependencies\.(?<key>[\w-]+)$/u;
const KEY_LINE =
  /^\s*(?<key>"[^"]+"|'[^']+'|[\w-]+)\s*(?:\.\s*(?<field>"[^"]+"|'[^']+'|[\w-]+)\s*)?=/u;
const PACKAGE_FIELD = /\bpackage\s*=\s*"(?<crate>[^"]+)"/u;
const PACKAGE_LINE = /^\s*package\s*=\s*"(?<crate>[^"]+)"/u;
const DOTTED_PACKAGE = /=\s*"(?<crate>[^"]+)"/u;
const COMMENT_TAIL = /^(?<code>(?:[^"'#]|"[^"]*"|'[^']*')*)#.*$/u;
const LOCK_NAME = /^name = "(?<name>[^"]+)"$/u;
const LOCK_VERSION = /^version = "(?<version>[^"]+)"$/u;

function textOfFile(file: string): string | undefined {
  return statSync(file, { throwIfNoEntry: false })?.isFile()
    ? readFileSync(file, 'utf8')
    : undefined;
}

function unquoted(text: string): string {
  return text.replaceAll(/["']/gu, '').trim();
}

function withoutComment(line: string): string {
  return line.replace(COMMENT_TAIL, '$<code>');
}

type Header = { readonly name: string; readonly array: boolean };

function headerOf(line: string): Header | undefined {
  const groups = TABLE_HEADER.exec(line)?.groups;
  const name = groups?.['name'];
  return name === undefined
    ? undefined
    : { name: unquoted(name), array: groups?.['array'] !== undefined };
}

function renamedCrate(lines: readonly string[], from: number): string | undefined {
  for (const line of lines.slice(from + 1)) {
    if (headerOf(line) !== undefined) {
      return undefined;
    }
    const crate = PACKAGE_LINE.exec(line)?.groups?.['crate'];
    if (crate !== undefined) {
      return crate;
    }
  }
  return undefined;
}

function renamedOf(line: string, field: string | undefined): string | undefined {
  if (field === undefined) {
    return PACKAGE_FIELD.exec(line)?.groups?.['crate'];
  }
  return field === 'package' ? DOTTED_PACKAGE.exec(line)?.groups?.['crate'] : undefined;
}

function fieldKey(raw: string | undefined): string | undefined {
  return raw === undefined ? undefined : unquoted(raw);
}

function keyEntry(line: string, index: number): [string, DependencyLine] | undefined {
  const groups = KEY_LINE.exec(line)?.groups;
  const rawKey = groups?.['key'];
  if (rawKey === undefined) {
    return undefined;
  }
  const key = unquoted(rawKey);
  const renamed = renamedOf(line, fieldKey(groups?.['field']));
  return [key, { line: index + 1, crate: renamed ?? key }];
}

type ManifestScan = {
  readonly lines: readonly string[];
  readonly found: Map<string, DependencyLine>;
  inTable: boolean;
};

function scanHeader(scan: ManifestScan, header: Header, index: number): void {
  scan.inTable = !header.array && DEPENDENCY_TABLE.test(header.name);
  const key = header.array ? undefined : DOTTED_DEPENDENCY.exec(header.name)?.groups?.['key'];
  if (key !== undefined && !scan.found.has(key)) {
    scan.found.set(key, { line: index + 1, crate: renamedCrate(scan.lines, index) ?? key });
  }
}

function scanEntry(scan: ManifestScan, line: string, index: number): void {
  const entry = scan.inTable ? keyEntry(line, index) : undefined;
  if (entry === undefined) {
    return;
  }
  const [key, declared] = entry;
  const known = scan.found.get(key);
  if (known === undefined) {
    scan.found.set(key, declared);
  } else if (declared.crate !== key) {
    scan.found.set(key, { line: known.line, crate: declared.crate });
  }
}

/**
 * The line of each dependency in a Cargo.toml, by the key it is declared under, in every
 * `dependencies`, `dev-dependencies` and `build-dependencies` table (target tables too). A renamed
 * dependency (`alias = { package = "crate" }`) is known by its key and carries its crate name.
 */
export function manifestDependencies(text: string): ReadonlyMap<string, DependencyLine> {
  const lines = text.split(/\r?\n/u).map(withoutComment);
  const scan: ManifestScan = { lines, found: new Map(), inTable: false };
  for (const [index, line] of lines.entries()) {
    const header = headerOf(line);
    if (header === undefined) {
      scanEntry(scan, line, index);
    } else {
      scanHeader(scan, header, index);
    }
  }
  return scan.found;
}

/** The dependencies of the Cargo.toml at `file`, or none when it is missing. */
export function readManifestDependencies(file: string): ReadonlyMap<string, DependencyLine> {
  return manifestDependencies(textOfFile(file) ?? '');
}

function lockedEntry(
  line: string,
  next: string | undefined,
): { name: string; version: string } | undefined {
  const name = LOCK_NAME.exec(line)?.groups?.['name'];
  const version = LOCK_VERSION.exec(next ?? '')?.groups?.['version'];
  return name === undefined || version === undefined ? undefined : { name, version };
}

/** The line of the `name` of every package in a Cargo.lock, by crate name, then by version. */
export function lockedPackages(
  text: string | undefined,
): ReadonlyMap<string, ReadonlyMap<string, number>> {
  const packages = new Map<string, Map<string, number>>();
  const lines = (text ?? '').split(/\r?\n/u);
  for (const [index, line] of lines.entries()) {
    const entry = lockedEntry(line, lines[index + 1]);
    if (entry !== undefined) {
      const versions = packages.get(entry.name) ?? new Map<string, number>();
      packages.set(entry.name, versions.set(entry.version, index + 1));
    }
  }
  return packages;
}

/** The packages of the Cargo.lock at `file`, or none when it is missing. */
export function readLockedPackages(
  file: string | undefined,
): ReadonlyMap<string, ReadonlyMap<string, number>> {
  return lockedPackages(file === undefined ? undefined : textOfFile(file));
}
