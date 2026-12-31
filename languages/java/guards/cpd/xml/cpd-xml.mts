import { decodeEntities } from '../../../../../shared/ingest/report-records.mts';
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
  ATTRIBUTE.lastIndex = 0;
  for (let found = ATTRIBUTE.exec(source); found !== null; found = ATTRIBUTE.exec(source)) {
    const value = found[2] ?? textOf(found[3]);
    attributes[textOf(found[1])] = value.includes('&') ? decodeEntities(value) : value;
  }
  return attributes;
}

function rangeOf(attributes: Attributes, nameOf: (reported: string) => string): CpdRange {
  const { path, line, endline, column, endcolumn } = attributes;
  return {
    file: nameOf(textOf(path)),
    line: Number(line),
    endLine: Number(endline),
    ...(column === undefined ? {} : { column: Number(column) }),
    ...(endcolumn === undefined ? {} : { endColumn: Number(endcolumn) }),
  };
}

export function byFile(left: Pick<CpdRange, 'file'>, right: Pick<CpdRange, 'file'>): number {
  return left.file === right.file ? 0 : left.file.localeCompare(right.file);
}

export function readCpdXml(xml: string, nameOf: (reported: string) => string): CpdXml {
  if (!REPORT_END.test(xml)) {
    throw new TypeError('XML element <pmd-cpd> is not closed');
  }
  const duplications: CpdDuplication[] = [];
  const errors: string[] = [];
  let open: Open | undefined;
  for (const [, closing, name, rest = ''] of xml.matchAll(TAG)) {
    if (name === 'duplication') {
      if (open !== undefined) {
        open.ranges.sort(byFile);
        duplications.push(open);
      }
      const { lines, tokens } = attributesOf(rest);
      open =
        closing === '' && !rest.endsWith('/')
          ? { lines: Number(lines), tokens: Number(tokens), ranges: [] }
          : undefined;
    } else if (name === 'file' && closing === '') {
      open?.ranges.push(rangeOf(attributesOf(rest), nameOf));
    } else if (name === 'error' && closing === '') {
      const { filename, msg } = attributesOf(rest);
      errors.push(`${textOf(filename)}: ${textOf(msg)}`);
    }
  }
  return { duplications, errors };
}
