import path from 'node:path';
import { pathToFileURL } from 'node:url';
import type { EngineFinding as Row } from '../../../../../shared/engine/engine-rows.mts';
import { writtenFile } from '../../../../../shared/engine/engine-run.mts';
import type { XmlElement } from '../../../../../shared/ingest/report-records.mts';
import { element, renderXml } from '../../../../../shared/xml/xml-write.mts';
import type { ResolvedRule } from './pmd-catalog.mts';
import {
  overriddenMessage,
  overriddenPriority,
  overriddenProperties,
  portablePattern,
} from './pmd-rule-parts.mts';

const CRASHED_RULE = '!';

export type RulesetScope = {
  readonly include: readonly string[];
  readonly exclude: readonly string[];
};

function matchesWhole(pattern: string, file: string): boolean {
  const portable = new RegExp(portablePattern(pattern));
  return new RegExp(`^(?:${portable.source})$`).test(file);
}

export function covers({ include, exclude }: RulesetScope, file: string): boolean {
  return (
    !exclude.some((pattern) => matchesWhole(pattern, file)) ||
    include.some((pattern) => matchesWhole(pattern, file))
  );
}

const DECLARATION = '<?xml version="1.0" encoding="UTF-8"?>\n';
const NAMESPACE = 'http://pmd.sourceforge.net/ruleset/2.0.0';
const EVERY_FILE = '.*';

function textElement(name: string, text: string): XmlElement {
  return { name, attrs: {}, children: [], text };
}

function ruleReference(rule: ResolvedRule): XmlElement {
  const message = overriddenMessage(rule);
  const priority = overriddenPriority(rule);
  const properties = overriddenProperties(rule);
  return element(
    'rule',
    { ref: `${rule.source}/${rule.name}`, ...(message === undefined ? {} : { message }) },
    [
      ...(priority === undefined ? [] : [textElement('priority', priority)]),
      ...(properties.length === 0 ? [] : [element('properties', {}, properties)]),
    ],
  );
}

export function renderedRuleset(
  name: string,
  { include, exclude }: RulesetScope,
  rules: readonly ResolvedRule[],
): string {
  const ruleset = element('ruleset', { name, xmlns: NAMESPACE }, [
    textElement('description', name),
    ...exclude.map((pattern) => textElement('exclude-pattern', pattern)),
    ...include.map((pattern) => textElement('include-pattern', pattern)),
    ...rules.map(ruleReference),
  ]);
  return `${DECLARATION}${renderXml(ruleset)}\n`;
}

export function onlyFiles(files: readonly string[]): RulesetScope {
  return { exclude: [EVERY_FILE], include: files.map((file) => String.raw`\Q${file}\E`) };
}

type SplitRules = RulesetScope & {
  readonly name: string;
  readonly onEngine: readonly ResolvedRule[];
  readonly onPmd: readonly ResolvedRule[];
};

/** The rulesets PMD runs: whole ones, and of a split one its PMD rules and its engine rules on unparsed files. */
export function pmdRulesetFiles(
  { reportDir, rulesets }: { readonly reportDir: string; readonly rulesets: readonly string[] },
  splits: ReadonlyMap<string, SplitRules>,
  unparsed: readonly string[],
): string[] {
  return rulesets.flatMap((file, index) => {
    const split = splits.get(file);
    if (split === undefined) {
      return [file];
    }
    const base = `pmd-${String(index)}`;
    const again = unparsed.filter((source) => covers(split, source));
    return [
      ...(split.onPmd.length === 0
        ? []
        : [
            writtenFile(
              path.join(reportDir, `${base}-coded.xml`),
              renderedRuleset(split.name, split, split.onPmd),
            ),
          ]),
      ...(again.length === 0 || split.onEngine.length === 0
        ? []
        : [
            writtenFile(
              path.join(reportDir, `${base}-unparsed.xml`),
              renderedRuleset(`${split.name}-unparsed`, onlyFiles(again), split.onEngine),
            ),
          ]),
    ];
  });
}

export function isCrashed(row: Row): boolean {
  return row.rule.startsWith(CRASHED_RULE);
}

export function sarifOf(rows: readonly Row[], levels: ReadonlyMap<string, string>): string {
  const results = rows.map(({ file, rule, line, column, message }) => ({
    ruleId: rule,
    message: { text: message },
    level: levels.get(rule) ?? 'warning',
    locations: [
      {
        physicalLocation: {
          artifactLocation: { uri: pathToFileURL(file).href },
          region: { startLine: line, startColumn: column },
        },
      },
    ],
  }));
  return JSON.stringify({
    version: '2.1.0',
    runs: [{ tool: { driver: { name: 'PMD', rules: [] } }, results }],
  });
}

export function crashLog(rows: readonly Row[]): string {
  return rows
    .map(
      ({ rule, file }) =>
        `Exception applying rule ${rule.slice(CRASHED_RULE.length)} on file ${file}, continuing with next rule\n`,
    )
    .join('');
}
