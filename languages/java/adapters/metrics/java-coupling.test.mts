import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { parseAnalyzerReport } from '../../../../core/diff/comparison/finding-schema.mts';
import { analyzeJavaCoupling, parseJdeps, readCouplingFindings } from './java-coupling.mts';
import { kotlinModules } from '../kotlin/kotlin-metrics.mts';
import type { CouplingReport } from './java-coupling-types.mts';

const temporaryRoots: string[] = [];

afterEach(() => {
  for (const root of temporaryRoots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const CLASSES = [
  'client.A',
  'client.B',
  'client.C',
  'stable.S',
  'stable.S$Helper',
  'churn.U',
  'leaf.L',
  'Main',
];
const JDEPS = `classes -> java.base
classes -> classes
   client.A                  -> java.lang.Object                                   java.base
   client.A                  -> stable.S                                           classes
   client.B                  -> stable.S                                           classes
   client.C                  -> stable.S                                           classes
   client.B                  -> client.A                                           classes
   stable.S                  -> churn.U                                            classes
   stable.S                  -> stable.S$Helper                                    classes
   stable.S$Helper           -> leaf.L                                             classes
   churn.U                   -> leaf.L                                             classes
   churn.U                   -> org.other.Library                                  not found
   leaf.L                    -> java.lang.String                                   java.base
   Main                      -> client.A                                           classes
`;

const fileOf = (name: string) => `src/main/java/${name.replaceAll('.', '/')}.java`;
const analyze = () => analyzeJavaCoupling({ classes: CLASSES, edges: parseJdeps(JDEPS), fileOf });
const packageOf = (report: CouplingReport, name: string) =>
  report.packages.find((entry) => entry.name === name);
function packageUnit(root: string, files: readonly string[]) {
  const [name = ''] = (files[0] ?? '').split('/');
  return {
    unit: `package ${name}`,
    folders: [`${root}/${name}`],
    files: files.map((file) => `${root}/${file}`),
    count: files.length,
  };
}
const STABLE_CAUSE = {
  folders: ['src/main/java/stable'],
  units: [
    ['churn/U.java'],
    ['client/A.java', 'client/B.java', 'client/C.java'],
    ['leaf/L.java'],
  ].map((files) => packageUnit('src/main/java', files)),
};

describe('parseJdeps', () => {
  it('reads class edges and skips the headers', () => {
    const edges = parseJdeps(JDEPS);

    expect(edges).toHaveLength(12);
    expect(edges[0]).toEqual({ source: 'client.A', target: 'java.lang.Object' });
    expect(edges.some((edge) => edge.source === 'classes')).toBe(false);
  });
});

describe('analyzeJavaCoupling', () => {
  it('counts distinct files across the graph of main classes only', () => {
    const report = analyze();

    expect(report.summary).toEqual({ modules: 7, dependencies: 8, packages: 5 });
    const stableS = report.modules.find((entry) => entry.file.endsWith('/stable/S.java'));
    expect(stableS).toEqual({
      file: 'src/main/java/stable/S.java',
      fanIn: 3,
      fanOut: 2,
      totalCoupling: 5,
      instability: 0.4,
    });
    expect(report.modules.find((entry) => entry.file.endsWith('/Main.java'))).toEqual({
      file: 'src/main/java/Main.java',
      fanIn: 0,
      fanOut: 1,
      totalCoupling: 1,
      instability: 1,
    });
  });

  it('computes package fan-in, fan-out and instability from files outside the package', () => {
    const report = analyze();

    expect(packageOf(report, 'client')).toEqual({
      name: 'client',
      modules: 3,
      fanIn: 1,
      fanOut: 1,
      instability: 0.5,
      cohesion: {
        internalEdges: 1,
        edgeDensity: 0.1667,
        connectedComponents: 2,
        largestComponentShare: 0.6667,
      },
    });
    expect(packageOf(report, 'stable')).toEqual({
      name: 'stable',
      modules: 1,
      fanIn: 3,
      fanOut: 2,
      instability: 0.4,
      cohesion: {
        internalEdges: 0,
        edgeDensity: undefined,
        connectedComponents: 1,
        largestComponentShare: 1,
      },
    });
    expect(packageOf(report, 'churn')).toEqual({
      name: 'churn',
      modules: 1,
      fanIn: 1,
      fanOut: 1,
      instability: 0.5,
      cohesion: {
        internalEdges: 0,
        edgeDensity: undefined,
        connectedComponents: 1,
        largestComponentShare: 1,
      },
    });
    expect(packageOf(report, 'leaf')).toEqual({
      name: 'leaf',
      modules: 1,
      fanIn: 2,
      fanOut: 0,
      instability: 0,
      cohesion: {
        internalEdges: 0,
        edgeDensity: undefined,
        connectedComponents: 1,
        largestComponentShare: 1,
      },
    });
    expect(packageOf(report, '(root)')).toEqual({
      name: '(root)',
      modules: 1,
      fanIn: 0,
      fanOut: 1,
      instability: 1,
      cohesion: {
        internalEdges: 0,
        edgeDensity: undefined,
        connectedComponents: 1,
        largestComponentShare: 1,
      },
    });
  });

  it('lists package edges that point at a less stable package', () => {
    expect(analyze().stabilityDirection).toEqual([
      { source: 'stable', target: 'churn', delta: 0.1, cause: STABLE_CAUSE },
    ]);
  });
});

describe('readCouplingFindings', () => {
  function reportsWith(files: Readonly<Record<string, string>>) {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-coupling-'));
    temporaryRoots.push(root);
    const reportRoot = path.join(root, 'build/nitpicker');
    mkdirSync(reportRoot, { recursive: true });
    for (const [name, text] of Object.entries(files)) {
      writeFileSync(path.join(reportRoot, name), text);
    }
    return { root, reportRoot };
  }

  it('reports nothing when jdeps did not run', () => {
    const { root, reportRoot } = reportsWith({});

    expect(
      readCouplingFindings(reportRoot, { projectRoot: root, sourceRoots: ['src/main/java'] }),
    ).toEqual([]);
  });

  it('names the file of a class whose source folder is the project folder itself', () => {
    const { root, reportRoot } = reportsWith({
      'jdeps.txt': '',
      'jdeps-classes.txt': 'demo.Orders\n',
    });
    const findings = readCouplingFindings(reportRoot, { projectRoot: root, sourceRoots: [''] });

    expect(
      findings.filter(({ rule }) => rule === 'module-coupling').map(({ path: file }) => file),
    ).toContain('demo/Orders.java');
  });

  it.each([
    ['a folder of another package', 'src/main/java/tools/Orders.java'],
    ['a Groovy folder', 'src/main/groovy/demo/Orders.java'],
    ['a Scala folder', 'src/main/scala/tools/Orders.java'],
  ])('names the file of a Java class that lies in %s', (_, file) => {
    const { root, reportRoot } = reportsWith({
      'jdeps.txt': '',
      'jdeps-classes.txt': 'demo.Orders\n',
    });
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), 'package demo;\n\nclass Orders {}\n');
    const findings = readCouplingFindings(reportRoot, {
      projectRoot: root,
      sourceRoots: ['src/main/java'],
    });

    expect(
      findings.filter(({ rule }) => rule === 'module-coupling').map((finding) => finding.path),
    ).toContain(file);
  });

  it('runs the shared rule: report-only metrics and an enforceable stability-direction', () => {
    const { root, reportRoot } = reportsWith({
      'jdeps.txt': JDEPS,
      'jdeps-classes.txt': `${CLASSES.join('\n')}\n`,
    });

    const findings = readCouplingFindings(reportRoot, {
      projectRoot: root,
      sourceRoots: ['src/main/java'],
    });

    expect(() => parseAnalyzerReport({ findings }, 'coupling')).not.toThrow();
    const enforceable = findings.filter((finding) => finding.classification === 'enforceable');
    expect(enforceable).toEqual([
      {
        tool: 'coupling',
        rule: 'stability-direction',
        path: 'stable',
        identity: 'package-edge:stable->churn',
        message: 'stable depends on less stable package churn',
        classification: 'enforceable',
        cause: STABLE_CAUSE,
      },
    ]);
    expect(findings.filter((finding) => finding.classification !== 'enforceable')).toHaveLength(68);
    expect(
      findings.find((finding) => finding.identity === 'package:stable:instability')?.['metric'],
    ).toEqual({ name: 'instability', value: 0.4 });
    expect(
      findings
        .filter(
          (finding) =>
            finding.rule === 'module-coupling' && finding.path === 'src/main/java/stable/S.java',
        )
        .map(({ identity }) => identity),
    ).toEqual(['module:fanIn', 'module:fanOut', 'module:totalCoupling', 'module:instability']);
  });
});

describe('two top-level classes in one file', () => {
  it('reports one module per file, so a comparison sees each module metric once', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-coupling-'));
    temporaryRoots.push(root);
    const reportRoot = path.join(root, 'build/nitpicker');
    mkdirSync(reportRoot, { recursive: true });
    writeFileSync(
      path.join(reportRoot, 'jdeps.txt'),
      `   index.Codec  -> index.CorruptedException  classes
   index.CorruptedException  -> java.lang.RuntimeException  java.base
   app.User  -> index.Codec  classes
`,
    );
    writeFileSync(
      path.join(reportRoot, 'jdeps-classes.txt'),
      'index.Codec\nindex.CorruptedException\napp.User\n',
    );
    const codec = 'src/main/java/index/Codec.java';

    const findings = readCouplingFindings(reportRoot, {
      projectRoot: root,
      sourceRoots: ['src/main/java'],
      files: new Map([['index.CorruptedException', codec]]),
    });

    const fanIn = findings.filter(
      (finding) => finding.rule === 'module-coupling' && finding.identity === 'module:fanIn',
    );
    expect(fanIn.map((finding) => finding.path).toSorted()).toEqual([
      'src/main/java/app/User.java',
      codec,
    ]);
    expect(() => parseAnalyzerReport({ findings }, 'coupling')).not.toThrow();
  });
});

describe('Kotlin classes', () => {
  const KOTLIN_CLASSES = [
    'client.Orders',
    'client.OrdersKt',
    'client.OrdersKt$total$1',
    'other.Reports',
    'stable.Core',
    'stable.Core$Companion',
    'stable.CoreKt',
    'churn.Volatile',
    'leaf.Leaf',
  ];
  const KOTLIN_JDEPS = `main -> /build/classes/kotlin/main
   client.Orders                  -> stable.Core                          main
   client.OrdersKt                -> stable.CoreKt                        main
   client.OrdersKt$total$1        -> stable.Core$Companion                main
   client.OrdersKt                -> kotlin.jvm.internal.Intrinsics       kotlin-stdlib-2.4.21.jar
   other.Reports                  -> stable.Core                          main
   stable.Core                    -> stable.Core$Companion                main
   stable.Core$Companion          -> churn.Volatile                       main
   stable.CoreKt                  -> churn.Volatile                       main
   churn.Volatile                 -> leaf.Leaf                            main
`;
  const kotlin = kotlinModules({
    functions: [],
    files: [
      { file: 'src/main/kotlin/client/Orders.kt', classes: ['client.Orders', 'client.OrdersKt'] },
      { file: 'src/main/kotlin/stable/Core.kt', classes: ['stable.Core', 'stable.CoreKt'] },
    ],
  });

  function analyzeKotlin() {
    return analyzeJavaCoupling({
      classes: KOTLIN_CLASSES,
      edges: parseJdeps(KOTLIN_JDEPS),
      fileOf: (name: string) =>
        kotlin.fileOf.get(name) ?? `src/main/kotlin/${name.replaceAll('.', '/')}.kt`,
      moduleOf: (name: string) => {
        const outer = name.split('$')[0] ?? '';
        return kotlin.moduleOf.get(outer) ?? outer;
      },
    });
  }

  it('makes a source file one module: the classes, file facade and nested classes of a file', () => {
    const report = analyzeKotlin();

    expect(report.summary).toEqual({ modules: 5, dependencies: 4, packages: 5 });
    expect(report.modules.map(({ file }) => file).sort()).toEqual([
      'src/main/kotlin/churn/Volatile.kt',
      'src/main/kotlin/client/Orders.kt',
      'src/main/kotlin/leaf/Leaf.kt',
      'src/main/kotlin/other/Reports.kt',
      'src/main/kotlin/stable/Core.kt',
    ]);
    const core = report.modules.find(({ file }) => file.endsWith('stable/Core.kt'));
    expect({ fanIn: core?.fanIn, fanOut: core?.fanOut }).toEqual({ fanIn: 2, fanOut: 1 });
  });

  it('finds a stability direction violation between Kotlin packages', () => {
    expect(analyzeKotlin().stabilityDirection).toEqual([
      {
        source: 'stable',
        target: 'churn',
        delta: 0.1667,
        cause: {
          folders: ['src/main/kotlin/stable'],
          units: ['churn/Volatile.kt', 'client/Orders.kt', 'leaf/Leaf.kt', 'other/Reports.kt'].map(
            (file) => packageUnit('src/main/kotlin', [file]),
          ),
        },
      },
    ]);
  });

  it('reads the Kotlin file of a class through the findings', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-coupling-'));
    temporaryRoots.push(root);
    const reportRoot = path.join(root, 'build/nitpicker');
    mkdirSync(reportRoot, { recursive: true });
    writeFileSync(path.join(reportRoot, 'jdeps.txt'), KOTLIN_JDEPS);
    writeFileSync(path.join(reportRoot, 'jdeps-classes.txt'), `${KOTLIN_CLASSES.join('\n')}\n`);

    const findings = readCouplingFindings(reportRoot, {
      projectRoot: root,
      sourceRoots: ['src/main/java'],
      kotlin,
    });

    expect(
      findings
        .filter(
          (finding) =>
            finding.rule === 'module-coupling' && finding.path === 'src/main/kotlin/stable/Core.kt',
        )
        .map(({ identity }) => identity),
    ).toEqual(['module:fanIn', 'module:fanOut', 'module:totalCoupling', 'module:instability']);
    expect(
      findings
        .filter((finding) => finding.classification === 'enforceable')
        .map(({ rule, identity }) => ({ rule, identity })),
    ).toEqual([{ rule: 'stability-direction', identity: 'package-edge:stable->churn' }]);
  });
});

describe('cycles', () => {
  function cycleRules(jdeps: string, permits?: string) {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-cycle-coupling-'));
    temporaryRoots.push(root);
    const reportRoot = path.join(root, 'build/nitpicker');
    mkdirSync(reportRoot, { recursive: true });
    writeFileSync(path.join(reportRoot, 'jdeps.txt'), `classes -> java.base\n${jdeps}`);
    writeFileSync(path.join(reportRoot, 'jdeps-classes.txt'), 'cyc.a.Alpha\ncyc.b.Beta\n');
    if (permits !== undefined) {
      writeFileSync(path.join(reportRoot, 'permits.txt'), permits);
    }
    return readCouplingFindings(reportRoot, { projectRoot: root, sourceRoots: ['src/main/java'] })
      .filter((finding) => finding.classification === 'enforceable')
      .map(({ rule, path: file, identity }) => ({ rule, path: file, identity }));
  }

  it('reports each package of a cycle from the jdeps graph', () => {
    const findings = cycleRules(
      '   cyc.a.Alpha    -> cyc.b.Beta     classes\n   cyc.b.Beta     -> cyc.a.Alpha    classes\n',
    );

    expect(findings).toEqual([
      { rule: 'package-cycle', path: 'src/main/java/cyc/a/Alpha.java', identity: 'cycle:cyc.a' },
      { rule: 'package-cycle', path: 'src/main/java/cyc/b/Beta.java', identity: 'cycle:cyc.b' },
    ]);
  });

  it('ignores the edge from a sealed type to the subtypes it permits', () => {
    const findings = cycleRules(
      '   cyc.a.Alpha    -> cyc.b.Beta     classes\n   cyc.b.Beta     -> cyc.a.Alpha    classes\n',
      'cyc.a.Alpha -> cyc.b.Beta\n',
    );

    expect(findings).toEqual([]);
  });
});

describe('coupling findings without a source root', () => {
  it('names a class by its package path', () => {
    const reportRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-coupling-rootless-'));
    temporaryRoots.push(reportRoot);
    writeFileSync(path.join(reportRoot, 'jdeps-classes.txt'), 'a.A\nb.B\n');
    writeFileSync(path.join(reportRoot, 'jdeps.txt'), '   a.A -> b.B x\n   b.B -> a.A x\n');

    expect(
      readCouplingFindings(reportRoot, { projectRoot: reportRoot, sourceRoots: [] })
        .filter(({ identity }) => identity === 'module:fanIn')
        .map(({ rule, path: file }) => [rule, file]),
    ).toEqual([
      ['module-coupling', 'a/A.java'],
      ['module-coupling', 'b/B.java'],
    ]);
  });
});
