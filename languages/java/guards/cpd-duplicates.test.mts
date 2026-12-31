import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { parseAnalyzerReport } from '../../../core/diff/comparison/finding-schema.mts';
import { readCpdXml } from './cpd/xml/cpd-xml.mts';
import { coveredByCpd, cpdClones, readCpdFindings, tokenShape } from './cpd-duplicates.mts';
import { isAccessorOnly, isDataTable } from './cpd/boilerplate.mts';

const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

type FileSpec = [string, number, number, string?];

const duplication = (lines: number, files: readonly FileSpec[]) => `
  <duplication lines="${String(lines)}" tokens="120">
${files
  .map(
    ([file, start, end, columns = '']) =>
      `    <file path="${file}" line="${String(start)}" endline="${String(end)}"${columns} ` +
      'begintoken="0" endtoken="9"/>',
  )
  .join('\n')}
    <codefragment><![CDATA[ignored]]></codefragment>
  </duplication>`;

const report = (...duplications: readonly string[]) =>
  `<?xml version="1.0"?>\n<pmd-cpd>\n  <file path="x" totalNumberOfTokens="1"/>${duplications.join('')}\n</pmd-cpd>\n`;

const LOGIC = Array.from(
  { length: 12 },
  (_, index) => `    total += compute(${String(index)}) * rate;`,
).join('\n');
const sourceWith = (name: string) =>
  `class ${name} {\n  int run(int rate) {\n    int total = 0;\n${LOGIC}\n    return total;\n  }\n}\n`;

function project(files: Readonly<Record<string, string>>) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-cpd-'));
  roots.push(root);
  const reportRoot = path.join(root, 'build/nitpicker');
  mkdirSync(reportRoot, { recursive: true });
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return { root, reportRoot };
}

const cpdIdentity: unknown = expect.stringMatching(/^cpd:pair:/);
const MAIN_A = 'src/main/java/demo/A.java';
const MAIN_B = 'src/main/java/demo/B.java';
const TEST_A = 'src/test/java/demo/ATest.java';
const TEST_B = 'src/test/java/demo/BTest.java';
const options = (root: string) => ({ projectRoot: root, testRoots: ['src/test/java'] });

function writeMainDuplication(reportRoot: string): void {
  writeFileSync(
    path.join(reportRoot, 'cpd.xml'),
    report(
      duplication(8, [
        [MAIN_A, 2, 9],
        [MAIN_B, 2, 9],
      ]),
    ),
  );
}

describe('isAccessorOnly', () => {
  it('treats getters, setters, fields and constructors that only assign as boilerplate', () => {
    const entity = `@Entity
public class Customer {
  @Id
  private Long id;
  private String name;
  public Customer(Long id, String name) {
    this.id = id;
    this.name = name;
  }
  public Long getId() {
    return this.id;
  }
  public void setName(String name) {
    this.name = name;
  }
}`;

    expect(isAccessorOnly(entity)).toBe(true);
  });

  it('treats the package line and imports as boilerplate', () => {
    const header = [
      'package com.example.a;',
      'import java.util.List;',
      'import static java.util.Map.entry;',
    ].join('\n');

    expect(isAccessorOnly(header)).toBe(true);
    expect(isAccessorOnly(`${header}\nclass A {\n  int f() {\n    return run();\n  }\n}`)).toBe(
      false,
    );
  });

  it('does not treat branching, calls or computed returns as boilerplate', () => {
    expect(isAccessorOnly('public int f(int a) {\n  if (a > 1) {\n    return a;\n  }\n}')).toBe(
      false,
    );
    expect(isAccessorOnly('public int f(int a) {\n  return a + 1;\n}')).toBe(false);
    expect(isAccessorOnly('public void f() {\n  run();\n}')).toBe(false);
    expect(isAccessorOnly('public void f() {\n  return;\n}')).toBe(false);
  });
});

describe('isDataTable', () => {
  it('treats enum constants and argument rows as data, and logic as code', () => {
    const constants =
      'enum Country {\n  AT("Austria", 43),\n  BE("Belgium", 32),\n  CH("Switzerland", 41);';
    const rows = 'Arguments.of("a", 1, true),\nArguments.of("b", 2, false),\n{"c", 3},';

    expect(isDataTable(constants)).toBe(true);
    expect(isDataTable(rows)).toBe(true);
    expect(isDataTable(LOGIC)).toBe(false);
  });

  it('treats constant collections built from literals as data', () => {
    const entries =
      'static final Map<String, Integer> CODES = Map.ofEntries(\n  entry("AT", 43),\n  Map.entry("BE", 32));';
    const list = 'private static final List<String> NAMES = List.of(\n  "ada",\n  "bob");';
    const computed = 'static final List<String> NAMES = List.of(\n  load(name),\n  "bob");';

    expect([entries, list, computed].map((fragment) => isDataTable(fragment))).toEqual([
      true,
      true,
      false,
    ]);
  });

  it('needs a number or a literal on each row, so a run of calls is code', () => {
    const rows = ['{1, 2},', '{"a", 3}', '});', '0.5, 1.5,'];
    const calls = ['validate();', 'repository.flush();', 'LOG.info("saved order");', 'count++;'];

    expect(isDataTable(rows.join('\n'))).toBe(true);
    expect(calls.map((line) => isDataTable(line))).toEqual([false, false, false, false]);
  });
});

describe('cpdClones', () => {
  it('pairs the first file by path with each other file and reads the source text', () => {
    const { root } = project({ [MAIN_A]: sourceWith('A'), [MAIN_B]: sourceWith('B') });
    const sides: FileSpec[] = [
      [MAIN_A, 2, 4],
      [MAIN_B, 2, 4],
      [TEST_A, 1, 3],
    ];
    const fragment = '  int run(int rate) {\n    int total = 0;\n    total += compute(0) * rate;';
    const clone = (second: { file: string; line: number; endLine: number }) => ({
      first: { file: MAIN_A, line: 2, endLine: 4 },
      second,
      fragment,
      shape: tokenShape(fragment),
      lines: 7,
      tokens: 120,
    });
    const expected = [
      clone({ file: MAIN_B, line: 2, endLine: 4 }),
      clone({ file: TEST_A, line: 1, endLine: 3 }),
    ];

    expect(cpdClones(readCpdXml(report(duplication(7, sides)), String), root)).toEqual(expected);
    expect(cpdClones(readCpdXml(report(duplication(7, sides.toReversed())), String), root)).toEqual(
      expected,
    );
  });

  it('reads the columns CPD reports and shapes the text by its tokens alone', () => {
    const text = 'int a = 1; if (b) {\n  call("x;", \'}\', 2.5e-3, a.b); // done\n} c();\n';
    const { root } = project({ [MAIN_A]: text, [MAIN_B]: text });
    const columns = ' column="12" endcolumn="2"';
    const xml = report(
      duplication(3, [
        [MAIN_B, 1, 3, columns],
        [MAIN_A, 1, 3, columns],
      ]),
    );

    const [clone] = cpdClones(readCpdXml(xml, String), root);

    expect(clone?.first).toEqual({ file: MAIN_A, line: 1, endLine: 3, column: 12, endColumn: 2 });
    expect(clone?.shape).toBe('(){(,,,.);}');
  });
});

describe('readCpdFindings', () => {
  it('reports a renamed copy as a duplicate-clone with the usual message', () => {
    const { root, reportRoot } = project({ [MAIN_A]: sourceWith('A'), [MAIN_B]: sourceWith('B') });
    writeFileSync(
      path.join(reportRoot, 'cpd.xml'),
      report(
        duplication(8, [
          [path.join(root, MAIN_A), 2, 9],
          [path.join(root, MAIN_B), 2, 9],
        ]),
      ),
    );

    const findings = readCpdFindings(reportRoot, options(root));

    expect(findings).toEqual([
      {
        tool: 'duplicates',
        rule: 'duplicate-clone',
        path: MAIN_A,
        identity: cpdIdentity,
        location: { line: 2 },
        classification: 'enforceable',
        ratchet: {
          key: `pair:${MAIN_A}|${MAIN_B}:clone`,
          value: 120,
          divisible: true,
          mustKeepUnchangedLines: [
            { path: MAIN_A, startLine: 2, endLine: 9 },
            { path: MAIN_B, startLine: 2, endLine: 9 },
          ],
        },
        message: `This code repeats ${MAIN_B}:2 (8 lines). Keep one copy and call it from both places. If the repetition is intended, add ${MAIN_A} or ${MAIN_B} to "exclude" in nitpicker.config.json.`,
      },
    ]);
    expect(() => parseAnalyzerReport({ findings }, 'java')).not.toThrow();
  });

  it('keeps the identities when a literal or a name in a copy changes or CPD lists the files the other way', () => {
    const identities = (
      files: Readonly<Record<string, string>>,
      order: (sides: FileSpec[]) => FileSpec[],
    ) => {
      const { root, reportRoot } = project(files);
      const sides = [MAIN_A, MAIN_B, TEST_A].map((file): FileSpec => [
        file,
        2,
        9,
        ' column="3" endcolumn="6"',
      ]);
      writeFileSync(path.join(reportRoot, 'cpd.xml'), report(duplication(8, order(sides))));
      return readCpdFindings(reportRoot, options(root)).map((finding) => finding.identity);
    };
    const base = {
      [MAIN_A]: sourceWith('A'),
      [MAIN_B]: sourceWith('B'),
      [TEST_A]: sourceWith('C'),
    };
    const edited = {
      ...base,
      [MAIN_A]: sourceWith('A').replace('compute(3)', 'compute(30)').replace('rate)', 'factor)'),
    };

    const before = identities(base, (sides) => sides);

    expect(before).toHaveLength(2);
    expect(new Set(before).size).toBe(2);
    expect(identities(edited, (sides) => sides)).toEqual(before);
    expect(identities(edited, (sides) => sides.toReversed())).toEqual(before);
  });

  it('points test clones at a helper or a parameterized test', () => {
    const { root, reportRoot } = project({
      [TEST_A]: sourceWith('ATest'),
      [TEST_B]: sourceWith('BTest'),
    });
    writeFileSync(
      path.join(reportRoot, 'cpd.xml'),
      report(
        duplication(8, [
          [TEST_A, 2, 9],
          [TEST_B, 2, 9],
        ]),
      ),
    );

    const [finding] = readCpdFindings(reportRoot, options(root));

    expect(finding?.message).toBe(
      `This code repeats ${TEST_B}:2 (8 lines). Extract a helper, or fold the cases into one @ParameterizedTest. Keep one copy and call it from both places.`,
    );
  });

  it('keeps the identity of one clone when another clone between the same files goes or comes', () => {
    const second = Array.from(
      { length: 12 },
      (_, index) => `    if (rate > ${String(index)}) {\n      rate--;\n    }`,
    );
    const text = `${sourceWith('A')}\nclass Extra {\n  void slow(int rate) {\n${second.join('\n')}\n  }\n}\n`;
    const { root, reportRoot } = project({ [MAIN_A]: text, [MAIN_B]: text });
    const logic = duplication(8, [
      [MAIN_A, 2, 9],
      [MAIN_B, 2, 9],
    ]);
    const branches = duplication(30, [
      [MAIN_A, 21, 50],
      [MAIN_B, 21, 50],
    ]);
    const identities = (...duplications: readonly string[]) => {
      writeFileSync(path.join(reportRoot, 'cpd.xml'), report(...duplications));
      return readCpdFindings(reportRoot, options(root)).map((finding) => finding.identity);
    };

    const both = identities(logic, branches);

    expect(new Set(both).size).toBe(2);
    expect(
      [...identities(logic), ...identities(branches)].sort((left, right) =>
        left.localeCompare(right),
      ),
    ).toEqual([...both].sort((left, right) => left.localeCompare(right)));
  });

  it('marks a jscpd clone of the same lines as covered, in either order', () => {
    const { root, reportRoot } = project({ [MAIN_A]: sourceWith('A'), [MAIN_B]: sourceWith('B') });
    writeMainDuplication(reportRoot);
    const jscpd = (first: string, second: string, start: number) => ({
      first: { file: first, line: start },
      second: { file: second, line: start },
      lines: 6,
    });

    const covered = coveredByCpd([{ reportRoot }], root);

    expect(
      [jscpd(MAIN_A, MAIN_B, 3), jscpd(MAIN_B, MAIN_A, 3), jscpd(MAIN_A, MAIN_B, 40)].map((clone) =>
        covered(clone),
      ),
    ).toEqual([true, true, false]);
  });

  it('covers a jscpd clone of data rows that CPD reported and nitpicker dropped as boilerplate', () => {
    const rows = Array.from(
      { length: 8 },
      (_, index) => `    RATE_${String(index)}(${String(index)}, "r${String(index)}"),`,
    ).join('\n');
    const table = (name: string) => `enum ${name} {\n${rows}\n    ;\n}\n`;
    const { root, reportRoot } = project({ [MAIN_A]: table('A'), [MAIN_B]: table('B') });
    writeMainDuplication(reportRoot);
    const jscpd = { first: { file: MAIN_A, line: 2 }, second: { file: MAIN_B, line: 2 }, lines: 8 };

    expect({
      findings: readCpdFindings(reportRoot, options(root)),
      covered: coveredByCpd([{ reportRoot }], root)(jscpd),
    }).toEqual({ findings: [], covered: true });
  });

  it('does not stretch a jscpd clone past its last line when matching CPD clones', () => {
    const { root, reportRoot } = project({ [MAIN_A]: sourceWith('A'), [MAIN_B]: sourceWith('B') });
    writeFileSync(
      path.join(reportRoot, 'cpd.xml'),
      report(
        duplication(8, [
          [MAIN_A, 10, 17],
          [MAIN_B, 10, 17],
        ]),
      ),
    );
    const jscpd = (start: number) => ({
      first: { file: MAIN_A, line: start },
      second: { file: MAIN_B, line: start },
      lines: 6,
    });
    const covered = coveredByCpd([{ reportRoot }], root);

    expect([jscpd(4), jscpd(5)].map((clone) => covered(clone))).toEqual([false, true]);
  });

  it('covers no jscpd clone in a module where CPD failed, even with a stale report', () => {
    const { root, reportRoot } = project({ [MAIN_A]: sourceWith('A'), [MAIN_B]: sourceWith('B') });
    writeMainDuplication(reportRoot);
    writeFileSync(path.join(reportRoot, 'cpd-failed.txt'), '1\nboom\n');

    const covered = coveredByCpd([{ reportRoot }], root);

    expect(
      covered({ first: { file: MAIN_A, line: 3 }, second: { file: MAIN_B, line: 3 }, lines: 6 }),
    ).toBe(false);
  });

  it('skips accessor-only clones and a missing report', () => {
    const accessors = 'class P {\n  private int a;\n  public int getA() {\n    return a;\n  }\n}\n';
    const { root, reportRoot } = project({ [MAIN_A]: accessors, [MAIN_B]: accessors });
    writeFileSync(
      path.join(reportRoot, 'cpd.xml'),
      report(
        duplication(6, [
          [MAIN_A, 1, 6],
          [MAIN_B, 1, 6],
        ]),
      ),
    );

    expect(readCpdFindings(reportRoot, options(root))).toEqual([]);
    expect(readCpdFindings(path.join(root, 'nothing'), options(root))).toEqual([]);
  });

  it('reports overlapping windows of one file pair once and drops a copy of itself', () => {
    const { root, reportRoot } = project({ [MAIN_A]: sourceWith('A'), [MAIN_B]: sourceWith('B') });
    writeFileSync(
      path.join(reportRoot, 'cpd.xml'),
      report(
        duplication(8, [
          [MAIN_A, 2, 9],
          [MAIN_B, 2, 9],
        ]),
        duplication(8, [
          [MAIN_A, 3, 10],
          [MAIN_B, 3, 10],
        ]),
        duplication(6, [
          [MAIN_A, 3, 8],
          [MAIN_A, 5, 10],
        ]),
      ),
    );

    const findings = readCpdFindings(reportRoot, options(root));

    expect(findings.map((finding) => [finding.path, finding.location])).toEqual([
      [MAIN_A, { line: 2 }],
    ]);
  });

  it('skips enum tables and keeps a clone whose source it cannot read', () => {
    const table = Array.from(
      { length: 12 },
      (_, index) => `  C${String(index)}("n${String(index)}", ${String(index)}),`,
    );
    const enumWith = (name: string) => `enum ${name} {\n${table.join('\n')}\n  ;\n}\n`;
    const { root, reportRoot } = project({ [MAIN_A]: enumWith('A'), [MAIN_B]: enumWith('B') });
    writeFileSync(
      path.join(reportRoot, 'cpd.xml'),
      report(
        duplication(12, [
          [MAIN_A, 2, 13],
          [MAIN_B, 2, 13],
        ]),
        duplication(8, [
          ['src/main/java/demo/Gone.java', 2, 9],
          ['src/main/java/demo/Lost.java', 2, 9],
        ]),
      ),
    );

    const findings = readCpdFindings(reportRoot, options(root));

    expect(findings.map((finding) => finding.path)).toEqual(['src/main/java/demo/Gone.java']);
  });
});
