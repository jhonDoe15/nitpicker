import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { ingestFormatCheck } from './format-check.mts';
import { childrenAt, createLineIdentity, hashIdentity, parseXml } from './report-records.mts';
import { ingestCrapRows } from './lizard-crap.mts';
import { readStructureFunctions } from './structure-report.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-inputs-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('ingestFormatCheck', () => {
  it('reports each unformatted file once under the default tool', () => {
    const { findings } = ingestFormatCheck('src/a.ts\n\nsrc/a.ts\n');

    expect(findings.map(({ tool, path: file }) => [tool, file])).toEqual([
      ['formatter', 'src/a.ts'],
    ]);
  });
});

describe('readStructureFunctions', () => {
  it.each(['{"functions": "none"}', '{"functions": [1]}', '7'])(
    'reads no functions from the report %s',
    (text) => {
      writeFileSync(path.join(root, 'structure.json'), text);

      expect(readStructureFunctions(root)).toEqual([]);
    },
  );
});

describe('report records', () => {
  it('reads single-quoted XML attributes and decodes their entities', () => {
    expect(parseXml(`<a one='1 &amp; 2' two="3"/>`).attrs).toEqual({ one: '1 & 2', two: '3' });
  });

  it('identifies a line beyond the end of the file by its parts alone', () => {
    writeFileSync(path.join(root, 'short.txt'), 'only\n');
    const identity = createLineIdentity('x', root);

    expect(identity({ file: 'short.txt', line: 9, parts: ['rule'] })).toBe(
      hashIdentity('x', ['rule', '']),
    );
    expect(identity({ file: 'other.txt', line: undefined, parts: ['rule'] })).toBe(
      hashIdentity('x', ['rule', '']),
    );
  });
});

describe('parseXml on broken documents', () => {
  it.each([
    ['<a><b></b>', 'XML element <a> is not closed'],
    ['<?xml version="1.0"?>', 'XML document has no root element'],
  ])('refuses %s', (text, message) => {
    expect(() => parseXml(text)).toThrow(new TypeError(message));
  });
});

describe('childrenAt', () => {
  const document = parseXml('<a><b><c id="1"/></b></a>');

  it('finds the children at a path and nothing below a missing element', () => {
    expect(childrenAt(document, 'b', 'c').map(({ attrs }) => attrs)).toEqual([{ id: '1' }]);
    expect(childrenAt(document, 'missing', 'c')).toEqual([]);
  });
});

describe('ingestCrapRows', () => {
  it('names a function after its long name, or nothing, when the coverage names none', () => {
    const rows = [
      { ccn: 9, file: 'a.go', longName: 'long', start: 1, end: 2 },
      { ccn: 9, file: 'a.go', start: 3, end: 4 },
    ];
    const { findings } = ingestCrapRows(rows, {}, () => ({ coverage: 0 }));

    expect(findings.map(({ symbol }) => symbol)).toEqual(['long', '']);
  });
});
