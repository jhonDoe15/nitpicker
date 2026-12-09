import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';

export const RULES_FOLDER = '.nitpicker/rules';

const EXTENSIONS = new Set(['.yaml', '.yml', '.json']);

export type CustomRulesFact = {
  readonly sources: readonly string[];
  readonly digest: string;
  /** The rule languages the preset runs. */
  readonly languages: readonly string[];
};

/** The rule languages each preset that runs custom rules takes. */
export const PRESET_RULE_LANGUAGES: Readonly<Record<string, readonly string[]>> = {
  typescript: ['typescript', 'javascript'],
  javascript: ['typescript', 'javascript'],
  java: ['java'],
};

function slashed(entry: string): string {
  return path.posix.normalize(entry.replaceAll('\\', '/')).replace(/\/$/u, '');
}

/** The rule files and folders a project names: `.nitpicker/rules/` when it exists, then each `customRules` entry. */
export function customRuleSources(
  projectRoot: string,
  configured: readonly string[] = [],
): string[] {
  const folder = existsSync(inside(projectRoot, RULES_FOLDER)) ? [RULES_FOLDER] : [];
  return [...new Set([...folder, ...configured.map(slashed)])];
}

function inside(root: string, relative: string): string {
  const base = path.resolve(root);
  const full = path.resolve(base, relative);
  if (full !== base && !full.startsWith(base + path.sep)) {
    throw new Error(`${relative} is outside the project ${root}`);
  }
  return full;
}

function skipped(name: string): boolean {
  return name.startsWith('.') || name === 'node_modules';
}

type Listing = { readonly folders: string[]; readonly files: string[] };

function listed(root: string, folder: string): Listing {
  const listing: Listing = { folders: [], files: [] };
  for (const entry of readdirSync(inside(root, folder), { withFileTypes: true })) {
    const child = `${folder}/${entry.name}`;
    if (statSync(inside(root, child)).isDirectory()) {
      listing.folders.push(...(skipped(entry.name) ? [] : [child]));
    } else if (EXTENSIONS.has(path.extname(entry.name).toLowerCase())) {
      listing.files.push(child);
    }
  }
  return listing;
}

function filesUnder(root: string, relative: string): string[] {
  if (!statSync(inside(root, relative)).isDirectory()) {
    return [relative];
  }
  const files: string[] = [];
  const pending = [relative];
  for (const folder of pending) {
    const listing = listed(root, folder);
    pending.push(...listing.folders);
    files.push(...listing.files);
  }
  return files;
}

/** Every rule file the sources hold, as the engine reads them, sorted; a source that does not exist is kept as is. */
export function customRuleFiles(projectRoot: string, sources: readonly string[]): string[] {
  const files = sources.flatMap((source) =>
    existsSync(inside(projectRoot, source)) ? filesUnder(projectRoot, source) : [source],
  );
  return [...new Set(files)].sort();
}

/** A hash of the rule files' paths and contents, so a changed rule changes the policy. */
function customRulesDigest(projectRoot: string, sources: readonly string[]): string {
  const hash = createHash('sha256');
  for (const file of customRuleFiles(projectRoot, sources)) {
    const absolute = inside(projectRoot, file);
    hash.update(`${file}\0`);
    hash.update(existsSync(absolute) ? readFileSync(absolute) : 'missing');
    hash.update('\0');
  }
  return hash.digest('hex');
}

/** The project's custom rules for the head policy, none when it names no rule file or folder. */
export function customRulesFact(
  projectRoot: string,
  configured: readonly string[] | undefined,
  preset: string | undefined,
): { readonly customRules?: CustomRulesFact } {
  const sources = customRuleSources(projectRoot, configured);
  const languages = PRESET_RULE_LANGUAGES[preset ?? 'typescript'] ?? [];
  return sources.length === 0 || languages.length === 0
    ? {}
    : { customRules: { sources, digest: customRulesDigest(projectRoot, sources), languages } };
}

/**
 * The rule files the working tree holds and the judged snapshot does not: the policy hash counts them, but the run
 * reads rule files from the snapshot.
 */
export function missingFromSnapshot(
  liveRoot: string,
  snapshotRoot: string,
  sources: readonly string[],
): string[] {
  if (path.resolve(liveRoot) === path.resolve(snapshotRoot)) {
    return [];
  }
  const present = (root: string, file: string): boolean => existsSync(inside(root, file));
  return customRuleFiles(liveRoot, sources).filter(
    (file) => present(liveRoot, file) && !present(snapshotRoot, file),
  );
}
