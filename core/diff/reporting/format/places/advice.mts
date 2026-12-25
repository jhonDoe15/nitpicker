import {
  routeFields,
  withoutExceptionRoute,
} from '../../../../../shared/messages/exception-sentence.mts';
import { addToGroup } from '../../../../../shared/lists/lists.mts';
import type { ReportEntry } from '../../../../../shared/values/findings.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { singleLine } from '../text.mts';

export type Advised = {
  readonly finding: ReportEntry;
  readonly label: string;
  readonly detail: string;
  readonly advice: readonly string[];
};

const SENTENCE_END = /[.!?](?=\s|$)/gu;
const ABBREVIATION = /\b(?:e\.g|i\.e)\.$/iu;

function endsInsideCode(text: string): boolean {
  return text.split('`').length % 2 === 0;
}

export function sentences(text: string): string[] {
  const parts: string[] = [];
  let start = 0;
  for (const match of text.matchAll(SENTENCE_END)) {
    const end = match.index + 1;
    const part = text.slice(start, end);
    if (!(ABBREVIATION.test(part) || endsInsideCode(part))) {
      parts.push(part.trim());
      start = end;
    }
  }
  const rest = text.slice(start).trim();
  return rest === '' ? parts : [...parts, rest];
}

export function hasRoute({ message }: ReportEntry): boolean {
  return routeFields(singleLine(message)).exception !== undefined;
}

export function bodyOf({ message }: ReportEntry): string {
  const text = singleLine(message);
  return routeFields(text).exception === undefined ? text : withoutExceptionRoute(text);
}

export function withoutRoute(finding: ReportEntry): ReportEntry {
  return { ...finding, message: bodyOf(finding) };
}

function labelOf({ tool, rule }: ReportEntry): string {
  return `${textOf(tool)}/${textOf(rule)}`;
}

function advisedRule(label: string, members: readonly ReportEntry[]): Advised[] {
  const known = new Map<unknown, readonly string[]>();
  for (const member of members) {
    if (!known.has(member.message)) {
      known.set(member.message, sentences(bodyOf(member)));
    }
  }
  const [first = [], ...others] = [...known.values()].map((list) => new Set(list));
  const advice = [...first].filter((sentence) => others.every((list) => list.has(sentence)));
  const shared = new Set(advice);
  const details = new Map(
    [...known].map(([message, list]) => [
      message,
      list.filter((text) => !shared.has(text)).join(' '),
    ]),
  );
  return members.map((finding) => ({
    finding,
    label,
    detail: details.get(finding.message) ?? '',
    advice,
  }));
}

export function advised(findings: readonly ReportEntry[]): Advised[] {
  const rules = new Map<string, ReportEntry[]>();
  for (const finding of findings) {
    addToGroup(rules, labelOf(finding), finding);
  }
  const byFinding = new Map(
    [...rules].flatMap(([label, members]) =>
      advisedRule(label, members).map((entry) => [entry.finding, entry]),
    ),
  );
  return findings.flatMap((finding) => byFinding.get(finding) ?? []);
}
