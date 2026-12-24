import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { CONFIG_FILE_NAME } from '../../../shared/config.mts';
import { PRESETS, presetTitle } from '../../../shared/reference/entry.mts';
import {
  entryFacts,
  entryLinks,
  linkUrl,
  plainText,
  repositoryUrl,
} from '../../../shared/reference/facts.mts';
import { fixStatusIn } from '../../../shared/reference/fix-status.mts';
import {
  closestIds,
  indexEntries,
  lookupEntries,
  readReferenceEntries,
  referenceUrl,
} from '../../../shared/reference/store.mts';
import type {
  EntryIndex,
  FactLine,
  RuleEntry,
} from '../../../shared/reference/typed/entry-types.mts';
import { chainOf } from '../../../shared/traversal.mts';
import { applyDisable, readConfigFile } from '../../configuration/config.mts';
import { presetAnalyzers } from '../../configuration/preset-analyzers.mts';
import { withLanguages } from '../../languages/language-table.mts';
import { docsRootUrl } from '../../../shared/messages/docs-url.mts';
import { textsOf } from '../../../shared/values/readers.mts';
import { analyzersOf } from '../../../shared/values/analyzers.mts';
import type { ExitCode, TextOutput } from '../../cli-context.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { filterText, labelFilter, matchesFilter } from '../../labels/taxonomy.mts';

type Reference = { readonly index: EntryIndex; readonly root: string | undefined };

type ReferenceCli = {
  readonly docsRoot?: () => string | undefined;
  readonly commandArguments: readonly string[];
  readonly stdout: TextOutput;
  readonly stderr: TextOutput;
  readonly currentProjectRoot?: string | undefined;
  readonly environment: NodeJS.ProcessEnv;
};

type RulesOptions = { preset?: string; tool?: string; fixable: boolean; labels: string[] };

type RulesProperty = 'preset' | 'tool' | 'label';

const EXPLAIN_USAGE = 'Usage: nitpicker explain <tool/rule>...\n';
const RULES_USAGE = `Usage: nitpicker rules [--preset <${PRESETS.join('|')}>] [--tool <name>] [--label <label>]... [--fixable]\n`;
const DEFAULT_PRESET = 'typescript';
const FIRST_SENTENCE = /^.*?[.!?](?=\s|$)/su;
const INDENT = '  ';
const CHECKS_PAGE = 'checks';
const CHECKS_CATALOG = 'spec/checks.md';
const CATEGORY_ANCHOR = 'quality-area-checks';

function factLines(
  { label, text = '', items, code }: FactLine,
  root: string | undefined,
): string[] {
  if (code !== undefined) {
    return [`${label}:`, ...code.split('\n').map((line) => `${INDENT}${line}`)];
  }
  return items === undefined
    ? [`${label}: ${plainText(text, root)}`]
    : [`${label}:`, ...items.map((item) => `${INDENT}- ${plainText(item, root)}`)];
}

function urlLines(label: string, url: string | undefined): string[] {
  return url === undefined ? [] : [`${label}: ${url}`];
}

function explainText(entry: RuleEntry, root: string | undefined): string {
  return [
    entry.id,
    plainText(entry.summary, root),
    '',
    ...entryFacts(entry).flatMap((fact) => factLines(fact, root)),
    ...entryLinks(entry).flatMap((link) => urlLines(link.label, linkUrl(link, root))),
    ...urlLines('Reference', referenceUrl(entry, root)),
    '',
  ].join('\n');
}

function categoryText(name: string, rules: readonly RuleEntry[], root: string | undefined): string {
  return [
    name,
    'A check nitpicker runs itself. Its rules (nitpicker explain <rule> describes one):',
    ...rules.map((entry) => `${INDENT}${summaryLine(entry, root)}`),
    ...urlLines('Checks catalog', repositoryUrl(CHECKS_CATALOG, CATEGORY_ANCHOR, root)),
    '',
  ].join('\n');
}

function explained({ index, root }: Reference, name: string): string[] {
  const found = lookupEntries(index, name);
  if (found.length > 0) {
    return found.map((entry) => explainText(entry, root));
  }
  const rules = index.entries.filter((entry) => entry.page === CHECKS_PAGE && entry.tool === name);
  return rules.length === 0 ? [] : [categoryText(name, rules, root)];
}

export function runExplainCommand({
  commandArguments,
  stdout,
  stderr,
  docsRoot = docsRootUrl,
}: ReferenceCli): number {
  if (commandArguments.includes('--help')) {
    stdout.write(EXPLAIN_USAGE);
    return 0;
  }
  if (
    commandArguments.length === 0 ||
    commandArguments.some((argument) => argument.startsWith('--'))
  ) {
    stderr.write(EXPLAIN_USAGE);
    return 2;
  }
  const reference: Reference = { index: indexEntries(readReferenceEntries()), root: docsRoot() };
  const index = reference.index;
  const texts = new Map(commandArguments.map((name) => [name, explained(reference, name)]));
  const unknown = commandArguments.filter((name) => texts.get(name)?.length === 0);
  stdout.write([...texts.values()].flat().join('\n'));
  for (const name of unknown) {
    const closest = closestIds(index, name);
    stderr.write(
      `nitpicker: unknown rule "${name}".${closest.length === 0 ? '' : ` Closest: ${closest.join(', ')}.`} ` +
        'Run nitpicker rules to list the rules.\n',
    );
  }
  return unknown.length === 0 ? 0 : 1;
}

const RULES_OPTIONS: ReadonlyMap<string, RulesProperty> = new Map([
  ['--preset', 'preset'],
  ['--tool', 'tool'],
  ['--label', 'label'],
]);
const FIXABLE_FLAG = '--fixable';
const FIXABLE_STATUSES: ReadonlyMap<string, string> = new Map([
  ['automatic', 'automatic'],
  ['review', 'with --fix --rule'],
]);

function splitOption(argument: string): readonly [string, string | undefined] {
  const equals = argument.indexOf('=');
  return equals === -1
    ? [argument, undefined]
    : [argument.slice(0, equals), argument.slice(equals + 1)];
}

function storeValue(options: RulesOptions, property: RulesProperty, value: string): void {
  if (property === 'label') {
    options.labels.push(value);
  } else {
    options[property] = value;
  }
}

function applyRulesOption(
  options: RulesOptions,
  argument: string,
  remaining: ArrayIterator<string>,
): string | undefined {
  const [flag, inline] = splitOption(argument);
  if (flag === FIXABLE_FLAG && inline === undefined) {
    options.fixable = true;
    return undefined;
  }
  const property = RULES_OPTIONS.get(flag);
  if (property === undefined) {
    return RULES_USAGE;
  }
  const value = inline ?? remaining.next().value;
  if (value === undefined || value === '' || value.startsWith('--')) {
    return `nitpicker: ${flag} requires a value.\n${RULES_USAGE}`;
  }
  storeValue(options, property, value);
  return undefined;
}

function readRulesOptions(
  commandArguments: readonly string[],
): { readonly options: RulesOptions; readonly error?: undefined } | { readonly error: string } {
  const options: RulesOptions = { fixable: false, labels: [] };
  const remaining = commandArguments.values();
  for (const argument of remaining) {
    const error = applyRulesOption(options, argument, remaining);
    if (error !== undefined) {
      return { error };
    }
  }
  if (options.preset !== undefined && !PRESETS.includes(options.preset)) {
    return {
      error: `nitpicker: --preset got "${options.preset}". Presets: ${PRESETS.join(', ')}.\n${RULES_USAGE}`,
    };
  }
  return { options };
}

function configRootFrom(start: string): string | undefined {
  const directories = chainOf(start, (directory) => {
    const parent = path.dirname(directory);
    return parent === directory ? undefined : parent;
  });
  return directories.find((directory) => existsSync(path.join(directory, CONFIG_FILE_NAME)));
}

function enabledAnalyzers(
  preset: string,
  config: NitpickerConfig,
  environment: NodeJS.ProcessEnv,
): ReadonlySet<string> {
  const analyzers = presetAnalyzers({ ...config, preset }, undefined, environment);
  const configured = config.preset === preset ? config : {};
  return new Set(analyzersOf(applyDisable(analyzers, configured)).map(({ name }) => name));
}

function reportsFor(names: readonly string[] | undefined, enabled: ReadonlySet<string>): boolean {
  return names !== undefined && (names.length === 0 || names.some((name) => enabled.has(name)));
}

function summaryLine(entry: RuleEntry, root: string | undefined): string {
  const sentence = FIRST_SENTENCE.exec(entry.summary)?.[0] ?? entry.summary;
  return `${entry.id}  ${plainText(sentence.replaceAll(/\s+/gu, ' '), root)}`;
}

function listedEntries(
  preset: string,
  config: NitpickerConfig,
  {
    tool,
    fixable,
    labels,
    environment,
  }: RulesOptions & { readonly environment: NodeJS.ProcessEnv },
): readonly RuleEntry[] {
  const enabled = enabledAnalyzers(preset, config, environment);
  const filter = labelFilter(labels);
  return readReferenceEntries()
    .filter(({ analyzers }) => reportsFor(analyzers[preset], enabled))
    .filter(
      (entry) => tool === undefined || [entry.tool, ...(entry.findingTools ?? [])].includes(tool),
    )
    .filter((entry) => !fixable || FIXABLE_STATUSES.has(fixStatusIn(entry, preset)))
    .filter((entry) => filter === undefined || matchesFilter(textsOf(entry.labels), filter));
}

function rulesPreset(
  options: RulesOptions,
  currentProjectRoot: string | undefined,
): { readonly preset: string; readonly config: NitpickerConfig } {
  const configRoot = configRootFrom(realpathSync(currentProjectRoot ?? process.cwd()));
  const config: NitpickerConfig = configRoot === undefined ? {} : readConfigFile(configRoot);
  const preset = options.preset ?? config.preset ?? DEFAULT_PRESET;
  return { preset, config };
}

function ruleLine(entry: RuleEntry, preset: string, fixable: boolean): string {
  const line = summaryLine(entry, docsRootUrl());
  const status = fixable ? FIXABLE_STATUSES.get(fixStatusIn(entry, preset)) : undefined;
  return status === undefined ? line : `${line} [${status}]`;
}

function rulesText(
  preset: string,
  listed: readonly RuleEntry[],
  { fixable, labels }: RulesOptions,
): string {
  const filter = labelFilter(labels);
  const labeled = filter === undefined ? '' : ` labeled ${filterText(filter)}`;
  return (
    `${presetTitle(preset)} preset: ${String(listed.length)} ${fixable ? 'fixable ' : ''}rules${labeled}. ` +
    'nitpicker explain <tool/rule> describes one.\n' +
    listed.map((entry) => `${ruleLine(entry, preset, fixable)}\n`).join('')
  );
}

export function runRulesCommand({
  commandArguments,
  stdout,
  stderr,
  currentProjectRoot,
  environment,
}: ReferenceCli): ExitCode {
  if (commandArguments.includes('--help')) {
    stdout.write(RULES_USAGE);
    return 0;
  }
  const read = readRulesOptions(commandArguments);
  if (read.error !== undefined) {
    stderr.write(read.error);
    return 2;
  }
  const { preset, config } = rulesPreset(read.options, currentProjectRoot);
  return withLanguages([preset], () => {
    const listed = listedEntries(preset, config, { ...read.options, environment });
    stdout.write(rulesText(preset, listed, read.options));
    return 0;
  });
}
