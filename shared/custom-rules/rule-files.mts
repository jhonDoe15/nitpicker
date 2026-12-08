import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';

export const RULES_FOLDER = '.nitpicker/rules';

const EXTENSIONS = new Set(['.yaml', '.yml', '.json']);

export type CustomRulesFact = { readonly sources: readonly string[]; readonly digest: string };

function slashed(entry: string): string {
  return path.posix.normalize(entry.replaceAll('\\', '/')).replace(/\/$/u, '');
}

/** The rule files and folders a project names: `.nitpicker/rules/` when it exists, then each `customRules` entry. */
export function customRuleSources(
  projectRoot: string,
  configured: readonly string[] = [],
): string[] {
  const folder = existsSync(path.join(projectRoot, RULES_FOLDER)) ? [RULES_FOLDER] : [];
  return [...new Set([...folder, ...configured.map(slashed)])];
}

function skipped(name: string): boolean {
  return name.startsWith('.') || name === 'node_modules';
}

function filesUnder(root: string, relative: string): string[] {
  const absolute = path.join(root, relative);
  if (!statSync(absolute).isDirectory()) {
    return [relative];
  }
  return readdirSync(absolute, { withFileTypes: true }).flatMap((entry) => {
    const child = `${relative}/${entry.name}`;
    if (statSync(path.join(absolute, entry.name)).isDirectory()) {
      return skipped(entry.name) ? [] : filesUnder(root, child);
    }
    return EXTENSIONS.has(path.extname(entry.name).toLowerCase()) ? [child] : [];
  });
}

/** Every rule file the sources hold, as the engine reads them, sorted; a source that does not exist is kept as is. */
export function customRuleFiles(projectRoot: string, sources: readonly string[]): string[] {
  const files = sources.flatMap((source) =>
    existsSync(path.join(projectRoot, source)) ? filesUnder(projectRoot, source) : [source],
  );
  return [...new Set(files)].sort();
}

/** A hash of the rule files' paths and contents, so a changed rule changes the policy. */
export function customRulesDigest(projectRoot: string, sources: readonly string[]): string {
  const hash = createHash('sha256');
  for (const file of customRuleFiles(projectRoot, sources)) {
    const absolute = path.join(projectRoot, file);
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
): { readonly customRules?: CustomRulesFact } {
  const sources = customRuleSources(projectRoot, configured);
  return sources.length === 0
    ? {}
    : { customRules: { sources, digest: customRulesDigest(projectRoot, sources) } };
}
