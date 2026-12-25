import { existsSync, readdirSync, readFileSync, writeFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { fieldOf, parseJson, textOf } from '../../../../shared/values/readers.mts';

export type CheckstyleRow = {
  readonly file: string;
  readonly source: string;
  readonly line: number;
  readonly column: number;
  readonly message: string;
};

const ENTITY = /^&(?:[A-Za-z][A-Za-z0-9]*|#\d+|#x[0-9A-Fa-f]+);/u;
const SPECIAL: Readonly<Record<string, string>> = {
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&apos;',
};
const GUARDS_FOLDER = 'checkstyle-guards';
const MERGE_PLAN = 'merge-plan.json';
const REPORT_END = '</checkstyle>';
const REPORT_START = /<checkstyle\b[^>]*>/u;
const FIRST_PRINTABLE = 0x20;
const FIRST_C1_CONTROL = 0x7f;
const LAST_C1_CONTROL = 0x9f;
const HEXADECIMAL = 16;
const UTF8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

function isControl(code: number): boolean {
  return code < FIRST_PRINTABLE || (code >= FIRST_C1_CONTROL && code <= LAST_C1_CONTROL);
}

function escapedCharacter(character: string, rest: string): string {
  if (character === '&') {
    return ENTITY.test(rest) ? '&' : '&amp;';
  }
  const special = SPECIAL[character];
  if (special !== undefined) {
    return special;
  }
  if (character === '\n') {
    return '&#10;';
  }
  if (character === '\r') {
    return '';
  }
  const code = character.charCodeAt(0);
  return isControl(code) ? `&#x${code.toString(HEXADECIMAL)};` : character;
}

export function escaped(text: string): string {
  let result = '';
  let at = 0;
  for (const character of text) {
    result += escapedCharacter(character, text.slice(at));
    at += character.length;
  }
  return result;
}

function errorElement({ line, column, message, source }: CheckstyleRow): string {
  const at = column > 0 ? ` column="${String(column)}"` : '';
  return (
    `<error line="${String(line)}"${at} severity="warning" message="${escaped(message)}"` +
    ` source="${escaped(source)}"/>`
  );
}

export function fileElements(files: readonly string[], rows: readonly CheckstyleRow[]): string {
  const byFile = new Map<string, CheckstyleRow[]>();
  for (const row of rows) {
    const listed = byFile.get(row.file);
    if (listed === undefined) {
      byFile.set(row.file, [row]);
    } else {
      listed.push(row);
    }
  }
  return files
    .map((file) =>
      [
        `<file name="${escaped(file)}">`,
        ...(byFile.get(file) ?? []).map(errorElement),
        '</file>',
      ].join('\n'),
    )
    .join('\n');
}

export function checkstyleXml(version: string, body: string): string {
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<checkstyle version="${version}">`,
    ...(body === '' ? [] : [body]),
    REPORT_END,
    '',
  ].join('\n');
}

function reportContents(xml: string): string | undefined {
  const start = REPORT_START.exec(xml);
  const end = xml.lastIndexOf(REPORT_END);
  if (start === null || end < start.index) {
    return undefined;
  }
  return xml.slice(start.index + start[0].length, end).trim();
}

export function hasCheckstyleReport(file: string): boolean {
  return (
    statSync(file, { throwIfNoEntry: false })?.isFile() === true &&
    reportContents(readFileSync(file, 'utf8')) !== undefined
  );
}

export function reportBody(xml: string): string {
  const body = reportContents(xml);
  if (body === undefined) {
    throw new Error('the Checkstyle report has no <checkstyle> element');
  }
  return body;
}

function mergedReportText(own: string, engineReport: string): string {
  const body = reportBody(readFileSync(engineReport, 'utf8'));
  const end = own.lastIndexOf(REPORT_END);
  if (body === '' || !REPORT_START.test(own) || end < 0) {
    return own;
  }
  return `${own.slice(0, end)}${body}\n${own.slice(end)}`;
}

export function mergeReports(report: string, engineReport: string): void {
  if (!existsSync(report)) {
    return;
  }
  const own = UTF8.decode(readFileSync(report));
  const merged = mergedReportText(own, engineReport);
  if (merged !== own) {
    writeFileSync(report, merged);
  }
}

function enginePlansOf(reportRoot: string): readonly { report: string; engineReport: string }[] {
  const guards = insideFolder(reportRoot, GUARDS_FOLDER, 'guards folder');
  if (!existsSync(guards)) {
    return [];
  }
  return readdirSync(guards).flatMap((task) => {
    const file = insideFolder(guards, `${task}/${MERGE_PLAN}`, 'merge plan');
    if (!existsSync(file)) {
      return [];
    }
    const plan = parseJson(readFileSync(file, 'utf8'));
    return [
      {
        report: textOf(fieldOf(plan, 'report')),
        engineReport: textOf(fieldOf(plan, 'engineReport')),
      },
    ];
  });
}

export function readReportWithEngine(reportRoot: string, name: string): string {
  const own = readFileSync(insideFolder(reportRoot, name, 'report'), 'utf8');
  const plan = enginePlansOf(reportRoot).find((entry) => path.basename(entry.report) === name);
  return plan !== undefined && existsSync(plan.engineReport)
    ? mergedReportText(own, plan.engineReport)
    : own;
}
