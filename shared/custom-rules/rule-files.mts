import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { appendAll } from '../lists/lists.mts';
import { fieldOf, fieldsOf, listOf } from '../values/readers.mts';
import { callModule, parseWithModule } from '../values/parse-module.mts';
import { containedPath } from '../paths/contained-path.mts';

export const RULES_FOLDER = '.nitpicker/rules';

const EXTENSIONS = new Set(['.yaml', '.yml', '.json']);

export type CustomRulesFact = {
  readonly sources: readonly string[];
  readonly digest: string;
  /** The rule languages the preset runs. */
  readonly languages: readonly string[];
  /** Set when the Java analyzer runs the `java` rules in its build, with the build's classpath. */
  readonly javaAnalyzer?: true;
};

const DEFAULT_PRESET = 'typescript';
const JAVA = 'java';
const RULES_ANALYZER = 'custom-rules';

const PRESET_RULE_LANGUAGES: Readonly<Record<string, readonly string[]>> = {
  typescript: ['typescript', 'javascript'],
  javascript: ['typescript', 'javascript'],
  java: [JAVA],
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
  return containedPath(path.resolve(root), relative, {
    includeRoot: true,
    outside: (name) => `${name} is outside the project ${root}`,
  });
}

function skipped(name: string, absolute: string): boolean {
  return (
    name.startsWith('.') ||
    name === 'node_modules' ||
    existsSync(path.join(absolute, 'CACHEDIR.TAG'))
  );
}

type Listing = { readonly folders: string[]; readonly files: string[] };

function listed(root: string, folder: string): Listing {
  const listing: Listing = { folders: [], files: [] };
  for (const entry of readdirSync(inside(root, folder), { withFileTypes: true })) {
    const child = `${folder}/${entry.name}`;
    const absolute = inside(root, child);
    if (statSync(absolute).isDirectory()) {
      listing.folders.push(...(skipped(entry.name, absolute) ? [] : [child]));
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
    appendAll(pending, listing.folders);
    appendAll(files, listing.files);
  }
  return files;
}

/**
 * Every rule file the sources hold, as the engine finds them, sorted; a source that does not exist is kept as is.
 * The engine then leaves out the ones without a rule key, which the digest still counts.
 */
export function customRuleFiles(projectRoot: string, sources: readonly string[]): string[] {
  const files = sources.flatMap((source) =>
    existsSync(inside(projectRoot, source)) ? filesUnder(projectRoot, source) : [source],
  );
  return [...new Set(files)].sort();
}

function parsedRuleFile(text: string): unknown {
  const document = callModule('yaml', 'parseDocument', [text]);
  return listOf(fieldOf(document, 'errors')).length === 0
    ? parseWithModule('yaml', text)
    : undefined;
}

function writtenPlugin(text: string): string {
  const plugin = fieldOf(parsedRuleFile(text), 'plugin');
  return typeof plugin === 'string' ? plugin.trim() : '';
}

function pluginOf(projectRoot: string, ruleFile: string): string | undefined {
  const absolute = inside(projectRoot, ruleFile);
  if (!existsSync(absolute)) {
    return undefined;
  }
  const written = writtenPlugin(readFileSync(absolute, 'utf8'));
  if (written === '' || path.isAbsolute(written)) {
    return undefined;
  }
  return slashed(path.posix.join(path.posix.dirname(ruleFile), slashed(written)));
}

/** The rule files and the plugins they name: every file a run of the rules reads, sorted. */
export function customRuleInputs(projectRoot: string, sources: readonly string[]): string[] {
  const files = customRuleFiles(projectRoot, sources);
  const plugins = files.flatMap((file) => pluginOf(projectRoot, file) ?? []);
  return [...new Set([...files, ...plugins])].sort();
}

function customRulesDigest(projectRoot: string, sources: readonly string[]): string {
  const hash = createHash('sha256');
  for (const file of customRuleInputs(projectRoot, sources)) {
    const absolute = inside(projectRoot, file);
    hash.update(`${file}\0`);
    hash.update(existsSync(absolute) ? readFileSync(absolute) : 'missing');
    hash.update('\0');
  }
  return hash.digest('hex');
}

/**
 * The project's custom rules for the head policy, none when it names no rule file or folder. The Java analyzer runs
 * the `java` rules unless the project disables it.
 */
export function customRulesFact(
  projectRoot: string,
  configured: readonly string[] | undefined,
  {
    preset,
    disabled = [],
  }: { readonly preset: string | undefined; readonly disabled?: readonly string[] },
): { readonly customRules?: CustomRulesFact } {
  const sources = customRuleSources(projectRoot, configured);
  const languages = PRESET_RULE_LANGUAGES[preset ?? DEFAULT_PRESET] ?? [];
  if (sources.length === 0 || languages.length === 0) {
    return {};
  }
  const digest = customRulesDigest(projectRoot, sources);
  const javaAnalyzer =
    languages.includes(JAVA) && !disabled.includes(JAVA) && !disabled.includes(RULES_ANALYZER);
  return { customRules: { sources, digest, languages, ...(javaAnalyzer ? { javaAnalyzer } : {}) } };
}

export function withSelectedJavaAnalyzer<Policy extends object>(
  policy: Policy,
  selected: readonly string[],
): Policy {
  const customRules = fieldOf(policy, 'customRules');
  if (fieldOf(customRules, 'javaAnalyzer') !== true || selected.includes(JAVA)) {
    return policy;
  }
  const rest = Object.fromEntries(
    Object.entries(fieldsOf(customRules)).filter(([key]) => key !== 'javaAnalyzer'),
  );
  return { ...policy, customRules: rest };
}

/**
 * The rule files and plugins the working tree holds and the judged snapshot does not: the policy hash counts them,
 * but the run reads them from the snapshot.
 */
export function missingFromSnapshot(
  liveRoot: string,
  snapshotRoot: string,
  sources: readonly string[],
): string[] {
  if (path.resolve(liveRoot) === path.resolve(snapshotRoot)) {
    return [];
  }
  return customRuleInputs(liveRoot, sources).filter(
    (file) => existsSync(inside(liveRoot, file)) && !existsSync(inside(snapshotRoot, file)),
  );
}
