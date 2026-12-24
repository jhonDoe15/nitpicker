import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../shared/values/readers.mts';
import { ingestArchunit } from './archunit.mts';
import { descriptorTypes } from './constructors/constructor-match.mts';
import { ingestCrap, ingestCrapFunctions } from './crap.mts';
import { ingestErrorProne } from './errorprone/errorprone.mts';
import { ingestCheckstyle } from './formatting/checkstyle.mts';
import { ingestPit } from './pit.mts';
import type { FunctionUnit } from './units/unit-types.mts';

const fields = (findings: readonly unknown[], ...keys: string[]) =>
  findings.map((finding) => keys.map((key) => fieldOf(finding, key)));

describe('an ArchUnit report under <testsuites> with sparse test cases', () => {
  const resolvePath = (testClass: string) =>
    testClass === '' ? 'Rules.java' : `${testClass}.java`;

  it('names the rule and class from what the report does give', () => {
    const xml =
      '<testsuites><testsuite name="a.ShopTest"><testcase><failure/></testcase></testsuite>' +
      '<testsuite><testcase name="layers"><failure/></testcase></testsuite></testsuites>';

    expect(fields(ingestArchunit(xml, { resolvePath }).findings, 'rule', 'path')).toEqual([
      ['archunit', 'a.ShopTest.java'],
      ['layers', 'Rules.java'],
    ]);
  });

  it('reports nothing for violations it cannot place without a path resolver', () => {
    const xml =
      '<testsuite><testcase name="r" classname="a.T">' +
      '<failure message="Class &lt;a.B&gt; is wrong"/></testcase></testsuite>';

    expect(ingestArchunit(xml).findings).toEqual([]);
  });
});

describe('a method descriptor', () => {
  it('has no parameter types when the report gives none', () => {
    expect(descriptorTypes(undefined)).toBeUndefined();
  });
});

const fn: FunctionUnit = {
  ccn: 4,
  file: 'A.java',
  name: 'run',
  longName: 'run()',
  signature: 'run()',
  parameterTypes: [],
  start: 1,
  end: 9,
  lambda: false,
  lineScoped: false,
  lineFallback: false,
  numberedAmongSameSource: false,
};

describe('a JaCoCo report with attributes left out, read for CRAP', () => {
  it.each([
    ['a method without a name', '<class sourcefilename="A.java"><method line="2"/></class>'],
    [
      'a constructor of a class without a name',
      '<class sourcefilename="A.java"><method name="&lt;init>" line="2"/></class>',
    ],
    [
      'a counter without counts',
      '<class sourcefilename="A.java"><method name="run" line="2"><counter type="LINE"/></method></class>',
    ],
    ['a method without a line', '<class sourcefilename="A.java"><method name="run"/></class>'],
  ])('knows no coverage from %s', (_case, classes) => {
    const xml = `<report><package name="">${classes}</package></report>`;

    const { findings } = ingestCrapFunctions([fn], xml, { unknownMessage: 'unknown', limit: 1 });

    expect(findings).toHaveLength(1);
    expect(findings[0]?.message).toBe(
      'unknown If this is intended, add {"rule":"crap-coverage-unknown","paths":["A.java"],' +
        '"function":"run","reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('reads complexity from a structure entry and its name after the last dot', () => {
    const structure = [
      { name: 'A.run', complexity: 9, signature: 'run()', file: 'A.java', start: 1, end: 3 },
    ];

    const { findings } = ingestCrap(structure, '<report/>', { limit: 1 });

    expect(findings).toHaveLength(1);
  });
});

describe('an Error Prone diagnostic that cannot be placed', () => {
  it.each([
    ['names no file', { message: '[Check] text', line: 1 }],
    ['has no message', { file: 'A.java', line: 1 }],
  ])('is dropped when it %s', (_case, diagnostic) => {
    expect(ingestErrorProne(JSON.stringify([diagnostic])).findings).toEqual([]);
  });
});

describe('a Checkstyle report with attributes left out', () => {
  it('treats an error without a severity as enforceable and skips a file without a name', () => {
    const xml =
      '<checkstyle><file><error message="m"/></file>' +
      '<file name="A.java"><error message="m" source="s"/></file></checkstyle>';

    expect(fields(ingestCheckstyle(xml).findings, 'path', 'classification')).toEqual([
      ['A.java', 'enforceable'],
    ]);
  });
});

describe('an ArchUnit violation whose subject is no class name', () => {
  const xml =
    '<testsuite><testcase name="r" classname="a.T">' +
    '<failure message="Class &lt;Box&lt;T>> is wrong"/></testcase></testsuite>';

  it('counts as a failure without violations, placed at the rule class', () => {
    expect(
      fields(ingestArchunit(xml, { resolvePath: () => 'T.java' }).findings, 'path', 'message'),
    ).toEqual([['T.java', 'ArchUnit rule r failed without reporting violations']]);
    expect(ingestArchunit(xml).findings).toEqual([]);
  });
});

describe('a PIT report with fields left out', () => {
  const report = (body: string) =>
    `<mutations><mutation status="ODD">${body}</mutation></mutations>`;

  it('counts an unknown status and skips a mutant without a class', () => {
    const complete = '<mutatedClass>a.B</mutatedClass><sourceFile>B.java</sourceFile>';

    expect(fields(ingestPit(report(complete)).findings, 'identity').flat()).toEqual([
      'B||unknown|#1',
      'status:Unknown',
    ]);
    expect(ingestPit(report('<sourceFile>B.java</sourceFile>')).findings).toEqual([]);
  });
});
