import { decodeEntities } from '../../../../../shared/ingest/report-records.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { textOf } from '../../../../../shared/values/readers.mts';

export type CpdRange = {
  readonly file: string;
  readonly line: number;
  readonly endLine: number;
  readonly column?: number;
  readonly endColumn?: number;
};
export type CpdDuplication = {
  readonly lines: number;
  readonly tokens: number;
  readonly ranges: readonly CpdRange[];
};
export type CpdXml = {
  readonly duplications: readonly CpdDuplication[];
  readonly errors: readonly string[];
};

type Attributes = Partial<Record<string, string>>;
type Open = { readonly lines: number; readonly tokens: number; readonly ranges: CpdRange[] };

const TAG =
  /<!\[CDATA\[[\s\S]*?\]\]>|<!--[\s\S]*?-->|<(\/?)(duplication|file|error)(?=[\s/>])((?:[^>"']|"[^"]*"|'[^']*')*)>/g;
const ATTRIBUTE = /([^\s=/]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;
const REPORT_END =
  /(?:<\/pmd-cpd\s*|<pmd-cpd(?:[^>"']|"[^"]*"|'[^']*')*\/)>(?:\s|<!--[\s\S]*?-->|<\?[\s\S]*?\?>)*$/;

function attributesOf(source: string): Attributes {
  const attributes: Attributes = {};
  for (const [, name, quoted, apostrophed] of source.matchAll(ATTRIBUTE)) {
    const value = quoted ?? textOf(apostrophed);
    attributes[textOf(name)] = value.includes('&') ? decodeEntities(value) : value;
  }
  return attributes;
}

function rangesOf(closing: string, rest: string, nameOf: (reported: string) => string): CpdRange[] {
  if (closing !== '') {
    return [];
  }
  const { path, line, endline, column, endcolumn } = attributesOf(rest);
  return [
    {
      file: nameOf(textOf(path)),
      line: Number(line),
      endLine: Number(endline),
      ...(column === undefined ? {} : { column: Number(column) }),
      ...(endcolumn === undefined ? {} : { endColumn: Number(endcolumn) }),
    },
  ];
}

export function byFile(left: Pick<CpdRange, 'file'>, right: Pick<CpdRange, 'file'>): number {
  return left.file === right.file ? 0 : left.file.localeCompare(right.file);
}

function opened(closing: string, rest: string): Open | undefined {
  if (closing !== '' || rest.endsWith('/')) {
    return undefined;
  }
  const { lines, tokens } = attributesOf(rest);
  return { lines: Number(lines), tokens: Number(tokens), ranges: [] };
}

function errorOf(closing: string, rest: string): string[] {
  if (closing !== '') {
    return [];
  }
  const { filename, msg } = attributesOf(rest);
  return [`${textOf(filename)}: ${textOf(msg)}`];
}

function closed(open: Open | undefined): CpdDuplication[] {
  if (open === undefined) {
    return [];
  }
  open.ranges.sort(byFile);
  return [open];
}

function tagsOf(xml: string): RegExpExecArray[] {
  return [...xml.matchAll(TAG)].filter(([, , name]) => name !== undefined);
}

export function readCpdXml(xml: string, nameOf: (reported: string) => string): CpdXml {
  if (!REPORT_END.test(xml)) {
    throw new TypeError('XML element <pmd-cpd> is not closed');
  }
  const duplications: CpdDuplication[] = [];
  const errors: string[] = [];
  let open: Open | undefined;
  for (const [, closing = '', name, rest = ''] of tagsOf(xml)) {
    if (name === 'duplication') {
      appendAll(duplications, closed(open));
      open = opened(closing, rest);
    } else if (name === 'error') {
      appendAll(errors, errorOf(closing, rest));
    } else if (open !== undefined) {
      appendAll(open.ranges, rangesOf(closing, rest, nameOf));
    }
  }
  return { duplications, errors };
}
