import { blankComments, closingIndex, lineAt, splitTopLevel } from '../scanning/scan.mts';
import type { ColumnDeclaration, ReadText } from '../fact-types.mts';
import { textOf } from '../../../values/readers.mts';

type Declared = {
  readonly table: string;
  readonly column: string;
  readonly width: number | undefined;
  readonly at: number;
};

const OPEN = '[`"\\[]?';
const CLOSE = '[`"\\]]?';
const IDENT = `${OPEN}(\\w+)${CLOSE}`;
const TABLE_NAME = `(?:${OPEN}\\w+${CLOSE}\\.)?${OPEN}(\\w+)${CLOSE}`;
const TYPE_NAMES = String.raw`varchar2?|nvarchar2?|character\s+varying|char|nchar|character`;
const WIDTH_TYPE = String.raw`(?:national\s+)?(?:${TYPE_NAMES})\s*\(\s*(\d+)`;
const CREATE_TABLE = new RegExp(
  String.raw`create\s+(?:(?:global\s+)?temporary\s+)?table\s+(?:if\s+not\s+exists\s+)?${TABLE_NAME}\s*\(`,
  'giu',
);
const COLUMN_DEFINITION = new RegExp(String.raw`^\s*${IDENT}\s(.*)$`, 'isu');
const WIDTH_ONLY = new RegExp(`^${WIDTH_TYPE}`, 'iu');
const ALTER = new RegExp(
  String.raw`alter\s+table\s+(?:only\s+)?(?:if\s+exists\s+)?${TABLE_NAME}\s([^;]*)`,
  'giu',
);
const ADD_COLUMN = new RegExp(
  String.raw`\badd\s+(?:column\s+)?(?:if\s+not\s+exists\s+)?${IDENT}\s([^,;]*)`,
  'giu',
);
const CHANGE_COLUMN = new RegExp(
  String.raw`\b(?:alter\s+(?:column\s+)?${IDENT}\s+(?:set\s+data\s+)?type|modify\s+(?:column\s+)?${IDENT})\s([^,;]*)`,
  'giu',
);
const NOT_A_COLUMN =
  /^(?:constraint|primary|foreign|unique|key|index|check|exclude|fulltext|spatial)\b/iu;
const NATURAL = new Intl.Collator('en', { numeric: true });

function widthOf(typeText: string): number | undefined {
  const width = WIDTH_ONLY.exec(typeText.trim())?.[1];
  return width === undefined ? undefined : Number(width);
}

function createdColumns(text: string): Declared[] {
  return [...text.matchAll(CREATE_TABLE)].flatMap((match) => {
    const open = match.index + match[0].length - 1;
    const body = text.slice(open + 1, closingIndex(text, open));
    return splitTopLevel(body).flatMap(({ text: item, offset }) => {
      const column = COLUMN_DEFINITION.exec(item);
      return column === null || NOT_A_COLUMN.test(item.trim())
        ? []
        : [
            {
              table: textOf(match[1]),
              column: textOf(column[1]),
              width: widthOf(textOf(column[2])),
              at: open + 1 + offset,
            },
          ];
    });
  });
}

function alteredColumns(text: string): Declared[] {
  return [...text.matchAll(ALTER)].flatMap((match) => {
    const body = textOf(match[2]);
    const start = match.index + match[0].indexOf(body);
    const added = [...body.matchAll(ADD_COLUMN)].map((add) => ({
      column: textOf(add[1]),
      width: widthOf(textOf(add[2])),
      at: start + add.index,
    }));
    const changed = [...body.matchAll(CHANGE_COLUMN)].map((change) => ({
      column: textOf(change[1] ?? change[2]),
      width: widthOf(textOf(change[3])),
      at: start + change.index,
    }));
    return [...added, ...changed].map((entry) => ({ table: textOf(match[1]), ...entry }));
  });
}

function columnsOf(text: string): Declared[] {
  return [...createdColumns(text), ...alteredColumns(text)].sort(
    (left, right) => left.at - right.at,
  );
}

export function sqlColumnDeclarations(
  files: readonly string[],
  readText: ReadText,
): ColumnDeclaration[] {
  return files.flatMap((file) => {
    const text = readText(file);
    return text === undefined
      ? []
      : columnsOf(
          blankComments(text.replaceAll(/--[^\n]*/gu, (match) => ' '.repeat(match.length))),
        ).map((entry) => ({ ...entry, file, line: lineAt(text, entry.at) }));
  });
}

export function naturalOrder(files: readonly string[]): string[] {
  return [...files].sort((left, right) => NATURAL.compare(left, right));
}
