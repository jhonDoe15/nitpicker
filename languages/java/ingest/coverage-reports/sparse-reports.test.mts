import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { parseXml } from '../../../../shared/ingest/report-records.mts';
import { ingestGoCoverprofile } from './gocover.mts';
import { ingestJacocoBranches } from './jacoco-branches.mts';
import { jacocoLineUnits } from './jacoco-lines.mts';
import { ingestJacoco } from './jacoco.mts';
import { libraryBranchCount } from './kotlin-branches.mts';
import { ingestLcov } from './lcov.mts';

const fields = (findings: readonly unknown[], ...keys: string[]) =>
  findings.map((finding) => keys.map((key) => fieldOf(finding, key)));

describe('a JaCoCo report with attributes left out', () => {
  it('skips a counter without counts and a source file without a name', () => {
    const counter = '<counter type="LINE"/>';
    const xml = `<report><package><sourcefile>${counter}</sourcefile><sourcefile name="A.java">${counter}</sourcefile><class><method/></class></package></report>`;

    expect(ingestJacoco(xml).findings).toEqual([]);
  });

  it('names an uncovered method with what the report gives', () => {
    const xml =
      '<report><package><class sourcefilename="A.java"><method>' +
      '<counter type="LINE" missed="1" covered="0"/></method></class></package></report>';

    expect(fields(ingestJacoco(xml).findings, 'path', 'symbol')).toEqual([['A.java', '#']]);
  });

  it('counts no line as coverable when it holds no instructions', () => {
    const report = parseXml(
      '<report><package name="a"><sourcefile name="A.java"><line nr="3"/></sourcefile></package></report>',
    );

    expect(
      jacocoLineUnits(report)
        .get('a/A.java')
        ?.map((unit) => unit.lines),
    ).toEqual([{ covered: 0, total: 0 }]);
  });
});

describe('JaCoCo branches from a report with attributes left out', () => {
  it('finds nothing for a source file and lines that give no numbers', () => {
    const xml = '<report><package><sourcefile><line/></sourcefile></package></report>';

    expect(ingestJacocoBranches(xml).findings).toEqual([]);
  });

  it('skips a line with branches and no line number', () => {
    const xml =
      '<report><package name="a"><sourcefile name="A.java">' +
      '<line mb="1" cb="1"/></sourcefile></package></report>';

    expect(ingestJacocoBranches(xml, { sourceText: () => 'class A {}' }).findings).toEqual([]);
  });

  it('skips a line past the end of the source it belongs to', () => {
    const xml =
      '<report><package name="a"><sourcefile name="A.java">' +
      '<line nr="9" mb="1" cb="1"/></sourcefile></package></report>';

    expect(ingestJacocoBranches(xml, { sourceText: () => 'class A {}' }).findings).toEqual([]);
  });

  it('keeps the report path of a Kotlin source it cannot normalize', () => {
    const xml =
      '<report><package name=".."><sourcefile name="A.kt">' +
      '<line nr="1" mb="2"/><line nr="2"/></sourcefile></package></report>';

    expect(fields(ingestJacocoBranches(xml).findings, 'path', 'rule')).toEqual([
      ['A.kt', 'branch-source-not-found'],
    ]);
  });
});

describe('a Go cover profile', () => {
  it('reports no coverage for a block with no statements or a path outside the project', () => {
    const profile = 'mode: set\na.go:1.1,2.2 0 1\n../out.go:1.1,2.2 3 1\n';

    expect(ingestGoCoverprofile(profile, { modulePath: 'example.com/m' }).findings).toEqual([]);
  });
});

describe('an lcov record', () => {
  it('is skipped when its source is outside the project', () => {
    expect(ingestLcov('SF:../out.js\nDA:1,0\nend_of_record\n').findings).toEqual([]);
  });

  it('gives no line coverage when it lists no lines', () => {
    expect(ingestLcov('SF:a.js\nend_of_record\n').findings).toEqual([]);
  });
});

describe('library calls on a line', () => {
  it('counts the branches of every one it knows', () => {
    expect(libraryBranchCount('a.orEmpty().isNullOrBlank()')).toBe(6);
  });
});
