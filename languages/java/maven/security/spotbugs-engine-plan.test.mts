import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import {
  engineNoticeMessage,
  engineNoticesUnder,
} from '../../../../shared/engine/notices/engine-notices.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { moduleOf } from '../../builds/gradle-answer/read-answer.mts';
import { answeredModuleFields } from '../../builds/gradle-answer/test-support/gradle-files.mts';
import { compilerOf } from '../compile-sets/compiler-types.mts';
import { classFile } from '../test-support/class-constants.mts';
import { spotbugsEnginePlan, startSpotbugsEngine } from './spotbugs-engine-plan.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-maven-');
const REPORTS = mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-reports-'));

afterAll(() => {
  rmSync(REPORTS, { recursive: true, force: true });
});

function moduleIn(...compiled: readonly string[]) {
  const root = projectWith({});
  const source = path.join(root, 'src/main/java');
  const classes = path.join(root, 'target/classes');
  for (const name of ['p/A', 'p/B', 'p/package-info']) {
    mkdirSync(path.dirname(path.join(source, name)), { recursive: true });
    writeFileSync(path.join(source, `${name}.java`), 'package p; class Some {}');
  }
  for (const name of compiled) {
    mkdirSync(path.dirname(path.join(classes, name)), { recursive: true });
    writeFileSync(path.join(classes, `${name}.class`), '');
  }
  return {
    root,
    module: {
      basedir: root,
      sourceRoots: [source, path.join(root, 'missing')],
      outputDirectory: classes,
      compiler: {},
    },
  };
}

function expectedPlan(root: string, output: string) {
  return {
    reportDir: REPORTS,
    sources: ['A', 'B', 'package-info'].map((name) =>
      path.join(root, `src/main/java/p/${name}.java`),
    ),
    classpath: [],
    auxiliary: [],
    classes: [output],
    projectArguments: [],
    processorOutputs: [path.join(root, 'target/generated-sources/annotations')],
    generatedRoots: [],
    analyzeGenerated: false,
    runsProcessors: false,
    processorPath: [],
    javaHome: '/jdk',
  };
}

describe('spotbugsEnginePlan', () => {
  it('hands the engine every Java source javac compiled', () => {
    const { root, module } = moduleIn('p/A', 'p/B');

    const plan = spotbugsEnginePlan({
      module,
      reportDir: REPORTS,
      compiler: compilerOf({}),
      compileClasspath: ['/lib/a.jar'],
      auxiliary: ['/build/other/classes'],
      javaHome: '/jdk',
      analyzeGenerated: false,
    });

    expect(plan).toStrictEqual({
      reportDir: REPORTS,
      sources: ['A', 'B', 'package-info'].map((name) =>
        path.join(root, `src/main/java/p/${name}.java`),
      ),
      classpath: [],
      auxiliary: ['/build/other/classes'],
      classes: [module.outputDirectory],
      projectArguments: [],
      processorOutputs: [path.join(root, 'target/generated-sources/annotations')],
      generatedRoots: [],
      analyzeGenerated: false,
      runsProcessors: false,
      processorPath: ['/lib/a.jar'],
      javaHome: '/jdk',
    });
  });

  it('gives the engine the compile entries that exist, apart from the class directory, and SpotBugs its own list', () => {
    const { root, module } = moduleIn('p/A', 'p/B');
    const external = path.join(root, 'repository/lib.jar');
    mkdirSync(path.dirname(external), { recursive: true });
    writeFileSync(external, '');

    const plan = spotbugsEnginePlan({
      module,
      reportDir: REPORTS,
      compiler: compilerOf({}),
      compileClasspath: [external, '/missing/lib.jar', module.outputDirectory],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
    });

    expect(plan).toStrictEqual({
      ...expectedPlan(root, module.outputDirectory),
      classpath: [external],
      auxiliary: [],
      processorPath: [external, '/missing/lib.jar', module.outputDirectory],
      runsProcessors: true,
    });
  });

  it('carries the compiler release and source level to the engine', () => {
    const { root, module } = moduleIn('p/A', 'p/B');
    const options = {
      module,
      reportDir: REPORTS,
      compileClasspath: [],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
    };

    const plan = spotbugsEnginePlan({
      ...options,
      compiler: compilerOf({ release: '8', source: '11' }),
    });

    expect(plan).toStrictEqual({
      ...expectedPlan(root, module.outputDirectory),
      release: '8',
      source: '11',
    });
    expect(spotbugsEnginePlan({ ...options, compiler: compilerOf({}) })).toStrictEqual(
      expectedPlan(root, module.outputDirectory),
    );
  });

  it('takes the processors of a set the build tool answered for, and hides no newer JDK method by its level', () => {
    const { root, module } = moduleIn('p/A', 'p/B');
    const processed = path.join(root, 'build/processed');
    const fields = answeredModuleFields(root, { name: 'p', sets: [{ name: 'main' }] });
    const sets = moduleOf(fields).sets.map((set) => ({
      ...set,
      sources: ['package-info', 'B', 'A'].map((name) =>
        path.join(root, `src/main/java/p/${name}.java`),
      ),
      processorPath: [],
      processorOutput: processed,
    }));

    const plan = spotbugsEnginePlan({
      module: { ...module, answered: { sets } },
      reportDir: REPORTS,
      compiler: compilerOf({ release: '17' }),
      compileClasspath: ['/lib/a.jar'],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
    });

    expect(plan).toStrictEqual({
      ...expectedPlan(root, module.outputDirectory),
      processorOutputs: [processed],
    });
  });

  it('leaves SpotBugs every pattern when a source was not compiled or processors are declared', () => {
    const options = {
      reportDir: REPORTS,
      compileClasspath: [],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
    };
    const skipped = moduleIn('p/A');
    const compiled = moduleIn('p/A', 'p/B');

    expect(
      spotbugsEnginePlan({ ...options, module: skipped.module, compiler: compilerOf({}) }),
    ).toBeUndefined();
    expect(
      spotbugsEnginePlan({
        ...options,
        module: compiled.module,
        compiler: compilerOf({ compilerArgs: ['-processorpath', '/lib/processor.jar'] }),
      }),
    ).toBeUndefined();
    expect(
      spotbugsEnginePlan({
        ...options,
        module: compiled.module,
        compileClasspath: ['/lib/a.jar'],
        compiler: compilerOf({ proc: 'none', processorPaths: ['org.example:processor:1'] }),
      })?.processorPath,
    ).toStrictEqual([]);
  });

  it('says why it leaves a module to SpotBugs', () => {
    const said: string[] = [];
    const options = {
      compileClasspath: [],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
      log: { write: (line: string) => said.push(line) },
    };
    const skipped = moduleIn('p/A');
    const compiled = moduleIn('p/A', 'p/B');
    const reports = (root: string) => path.join(root, 'target/nitpicker');

    spotbugsEnginePlan({
      ...options,
      reportDir: reports(skipped.root),
      module: skipped.module,
      compiler: compilerOf({}),
    });
    spotbugsEnginePlan({
      ...options,
      reportDir: reports(compiled.root),
      module: compiled.module,
      compiler: compilerOf({ compilerArgs: ['-processorpath', '/lib/processor.jar'] }),
    });

    const start = 'nitpicker: the engine does not run its SpotBugs patterns, SpotBugs runs them:';
    const missing = path.join(skipped.root, 'src/main/java/p/B.java');
    expect(said).toStrictEqual([
      `${start} it found no class file for ${missing}\n`,
      `${start} the compiler arguments name annotation processors (-processorpath)\n`,
    ]);
    const why = `in module ${path.basename(skipped.root)}, it found no class file for ${missing}`;
    expect(engineNoticesUnder([reports(skipped.root)]).map(engineNoticeMessage)).toStrictEqual([
      `The SpotBugs patterns that run on the engine ran in SpotBugs instead: ${why}.`,
    ]);
  });

  it('hands the engine a module where only a source without a type has no class file', () => {
    const { root, module } = moduleIn('p/A');
    writeFileSync(path.join(root, 'src/main/java/p/B.java'), '// class B {}\n');

    const plan = spotbugsEnginePlan({
      module,
      reportDir: REPORTS,
      compiler: compilerOf({}),
      compileClasspath: [],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
    });

    expect(plan).toStrictEqual(expectedPlan(root, module.outputDirectory));
  });

  it('counts a source compiled when only classes of other names came from it', () => {
    const options = {
      reportDir: REPORTS,
      compiler: compilerOf({}),
      compileClasspath: [],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
    };
    const named = moduleIn('p/A');
    rmSync(path.join(named.module.outputDirectory, 'p/A.class'));
    writeFileSync(
      path.join(named.module.outputDirectory, 'p/First.class'),
      classFile({ sourceFile: 'A.java' }),
    );
    writeFileSync(
      path.join(named.module.outputDirectory, 'p/Helper.class'),
      classFile({ sourceFile: 'B.java' }),
    );
    writeFileSync(path.join(named.module.outputDirectory, 'p/notes.txt'), 'B.java');
    writeFileSync(
      path.join(named.module.outputDirectory, 'p/Broken.class'),
      Buffer.from([0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 65, 0, 9, 99]),
    );
    const other = moduleIn('p/A');
    writeFileSync(
      path.join(other.module.outputDirectory, 'p/Helper.class'),
      classFile({ sourceFile: 'C.java' }),
    );

    expect(spotbugsEnginePlan({ ...options, module: named.module })).toStrictEqual(
      expectedPlan(named.root, named.module.outputDirectory),
    );
    expect(spotbugsEnginePlan({ ...options, module: other.module })).toBeUndefined();
    expect(spotbugsEnginePlan({ ...options, module: moduleIn().module })).toBeUndefined();
  });

  it('reads declared processor paths as javac uses them, in place of the classpath', () => {
    const options = {
      reportDir: REPORTS,
      compileClasspath: ['/lib/a.jar'],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
    };
    const { root, module } = moduleIn('p/A', 'p/B');
    const declared = (...paths: string[]) =>
      spotbugsEnginePlan({ ...options, module, compiler: compilerOf({ processorPaths: paths }) });
    const planned = (fields: object) => ({
      ...expectedPlan(root, module.outputDirectory),
      ...fields,
    });

    expect(declared('org.projectlombok:lombok:1.18.36')).toStrictEqual(
      planned({ processors: 'lombok', lombokVersion: '1.18.36', runsProcessors: true }),
    );
    expect(
      declared('org.projectlombok:lombok:1.18.30', 'org.mapstruct:mapstruct-processor:1.6.3'),
    ).toStrictEqual(
      planned({ processors: 'lombok', lombokVersion: '1.18.30', runsProcessors: true }),
    );
    expect(declared('com.google.auto.service:auto-service:1.1.1')).toStrictEqual(
      planned({ processors: 'none', runsProcessors: true }),
    );
    expect(declared('org.example:processor:1')).toStrictEqual(
      planned({ processors: 'other', runsProcessors: true }),
    );
    expect(declared()).toStrictEqual(planned({ processorPath: ['/lib/a.jar'] }));
  });

  it('hands the engine generated sources as context unless SpotBugs analyzes them', () => {
    const options = {
      reportDir: REPORTS,
      compileClasspath: [],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
    };
    const { root, module } = moduleIn('p/A', 'p/B');
    const output = path.join(root, 'target/generated-sources/annotations');
    mkdirSync(path.join(output, 'p'), { recursive: true });

    const generated = { generatedRoots: [output], processorOutputs: [output] };
    expect(spotbugsEnginePlan({ ...options, module, compiler: compilerOf({}) })).toStrictEqual({
      ...expectedPlan(root, module.outputDirectory),
      ...generated,
    });
    writeFileSync(path.join(output, 'p/G.java'), '');
    expect(spotbugsEnginePlan({ ...options, module, compiler: compilerOf({}) })).toStrictEqual({
      ...expectedPlan(root, module.outputDirectory),
      ...generated,
    });
    expect(
      spotbugsEnginePlan({ ...options, analyzeGenerated: true, module, compiler: compilerOf({}) }),
    ).toStrictEqual({
      ...expectedPlan(root, module.outputDirectory),
      ...generated,
      analyzeGenerated: true,
    });
  });

  it('does not start the engine without an environment', () => {
    const { module } = moduleIn('p/A', 'p/B');

    expect(
      startSpotbugsEngine(
        { module, reportDir: REPORTS, auxiliary: [], analyzeGenerated: false },
        undefined,
      ),
    ).toBeUndefined();
  });

  it('does not start the engine when a source was not compiled', () => {
    const { module } = moduleIn('p/A');
    const engine = { compileClasspath: [], environment: {} };

    expect(
      startSpotbugsEngine(
        { module, reportDir: REPORTS, auxiliary: [], analyzeGenerated: false },
        engine,
      ),
    ).toBeUndefined();
  });
});
