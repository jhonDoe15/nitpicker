import {
  routeFields,
  withoutExceptionRoute,
} from '../../../../../shared/messages/exception-sentence.mts';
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

function bodyText(message: unknown): string {
  const text = singleLine(message);
  return routeFields(text).exception === undefined ? text : withoutExceptionRoute(text);
}

export function bodyOf({ message }: ReportEntry): string {
  return bodyText(message);
}

export function withoutRoute(finding: ReportEntry): ReportEntry {
  return { ...finding, message: bodyOf(finding) };
}

function labelOf({ tool, rule }: ReportEntry): string {
  return `${textOf(tool)}/${textOf(rule)}`;
}

function advisedRule(label: string, members: readonly ReportEntry[]): Advised[] {
  const texts = [...Map.groupBy(members, ({ message }) => message)].map(([message, same]) => ({
    same,
    list: sentences(bodyText(message)),
  }));
  const lists = texts.map(({ list }) => new Set(list));
  const advice = [...new Set(texts.flatMap(({ list }) => list))].filter((sentence) =>
    lists.every((list) => list.has(sentence)),
  );
  const shared = new Set(advice);
  return texts.flatMap(({ same, list }) => {
    const detail = list.filter((text) => !shared.has(text)).join(' ');
    return same.map((finding) => ({ finding, label, detail, advice }));
  });
}

export function advised(findings: readonly ReportEntry[]): Advised[] {
  const byFinding = new Map(
    [...Map.groupBy(findings, labelOf)].flatMap(([label, members]) =>
      advisedRule(label, members).map((entry) => [entry.finding, entry]),
    ),
  );
  return findings.map((finding) => byFinding.get(finding)).filter((entry) => entry !== undefined);
}
