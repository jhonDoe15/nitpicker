import { readFileSync, writeFileSync } from 'node:fs';
import { readReferenceEntries } from '../../../shared/reference/store.mts';
import { flatText, splitFirstSentence } from '../../../shared/reference/build/text.mts';
import { REFERENCE_SOURCES } from '../../languages/reference-sources.mts';
import { fieldOf, fieldsOf, isText, textOf } from '../../../shared/values/readers.mts';

export const ENGINE_DESCRIPTION_TABLES = ['java', 'errorprone', 'spotbugs', 'typescript'] as const;

export type EngineDescriptionTable = (typeof ENGINE_DESCRIPTION_TABLES)[number];

const TABLE_FOLDER = new URL('../../../engine/src/cli/rules/descriptions/', import.meta.url);
const OWN_FILE = new URL('./own-descriptions.json', import.meta.url);
const OWN = 'own';
const SPOTBUGS_PREFIX = 'spotbugs/';
const CONTRACTION = /(?<stem>\p{L})n t\b/gu;
const EXAMPLE = / e g .*$/u;
const INTERJECTION = /^d oh /u;

export type DescriptionSources = {
  readonly summaries: ReadonlyMap<string, string>;
  readonly spotbugsAnchors: ReadonlyMap<string, string>;
  readonly own: Readonly<Record<string, Readonly<Record<string, string>>>>;
};

export function tableFile(table: EngineDescriptionTable): URL {
  return new URL(`${table}.tsv`, TABLE_FOLDER);
}

export type SourceTexts = {
  readonly entries: readonly { readonly id: string; readonly summary?: unknown }[];
  readonly spotbugs: unknown;
  readonly own: unknown;
};

export function readDescriptionSources(): DescriptionSources {
  return descriptionSourcesOf({
    entries: readReferenceEntries(),
    spotbugs: REFERENCE_SOURCES.java.toolText.read('spotbugs'),
    own: JSON.parse(readFileSync(OWN_FILE, 'utf8')),
  });
}

export function descriptionSourcesOf({ entries, spotbugs, own }: SourceTexts): DescriptionSources {
  const summaries = new Map(
    entries.flatMap((entry) =>
      typeof entry.summary === 'string' ? [[entry.id, entry.summary] as const] : [],
    ),
  );
  const anchors = Object.entries(fieldsOf(fieldOf(spotbugs, 'rules'))).flatMap(
    ([pattern, text]): [string, string][] => {
      const anchor = fieldOf(text, 'anchor');
      return isText(anchor) && anchor !== '' ? [[pattern, anchor]] : [];
    },
  );
  return {
    summaries,
    spotbugsAnchors: new Map(anchors),
    own: isOwnTexts(own) ? own : {},
  };
}

function isOwnTexts(value: unknown): value is Record<string, Record<string, string>> {
  return (
    typeof value === 'object' &&
    value !== null &&
    Object.values(value).every(
      (texts: unknown) =>
        typeof texts === 'object' &&
        texts !== null &&
        Object.values(texts).every((text: unknown) => typeof text === 'string'),
    )
  );
}

export function spotbugsTitle(pattern: string, anchor: string): string {
  const suffix = `-${pattern.toLowerCase().replaceAll('_', '-')}`;
  const words = anchor.endsWith(suffix) ? anchor.slice(0, -suffix.length) : anchor;
  const title = words
    .split('-')
    .slice(1)
    .join(' ')
    .replaceAll(CONTRACTION, "$<stem>n't")
    .replace(EXAMPLE, '')
    .replace(INTERJECTION, "d'oh: ");
  return title.charAt(0).toUpperCase() + title.slice(1);
}

function oneLine(summary: string): string {
  const flat = flatText(summary);
  return textOf(splitFirstSentence(flat).first);
}

function ownLanguage(table: EngineDescriptionTable): string {
  return table === 'typescript' ? table : 'java';
}

function describe(
  table: EngineDescriptionTable,
  [name, source]: readonly [string, string],
  sources: DescriptionSources,
): string {
  if (source === OWN) {
    const text = sources.own[ownLanguage(table)]?.[name];
    if (text === undefined) {
      throw new Error(`${name}: no text in core/reference/engine/own-descriptions.json`);
    }
    return text;
  }
  const anchor = source.startsWith(SPOTBUGS_PREFIX)
    ? sources.spotbugsAnchors.get(source.slice(SPOTBUGS_PREFIX.length))
    : undefined;
  if (anchor !== undefined) {
    return spotbugsTitle(source.slice(SPOTBUGS_PREFIX.length), anchor);
  }
  const summary = sources.summaries.get(source);
  if (summary === undefined) {
    throw new Error(`${name}: the rule reference has no entry ${source}`);
  }
  return oneLine(summary);
}

function rowsOf(text: string): [string, string][] {
  return text
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => {
      const [name = '', source = ''] = line.split('\t');
      return [name, source];
    });
}

export function refreshedTable(
  table: EngineDescriptionTable,
  text: string,
  sources: DescriptionSources,
): string {
  return rowsOf(text)
    .map((row) => `${row.join('\t')}\t${describe(table, row, sources)}\n`)
    .join('');
}

export function writeEngineDescriptions(sources: DescriptionSources): void {
  for (const table of ENGINE_DESCRIPTION_TABLES) {
    const file = tableFile(table);
    const text = new TextDecoder('utf-8', { fatal: true }).decode(readFileSync(file));
    writeFileSync(file, refreshedTable(table, text, sources));
  }
}
