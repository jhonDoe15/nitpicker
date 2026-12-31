import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import {
  CERTAIN_RESULT,
  RUST_PRESET_RULE_IDS,
  RUST_TEST_RULE_IDS,
} from '../../catalog/rules/rule-ids.mts';
import { rustRuleFindings, type EngineRun } from './engine-rules.mts';
import type { RustContext, RustSource } from '../rust-types.mts';
import { eachStep } from './test-support/engine-steps.mts';
import { openCrashLog } from '../../../../shared/engine/notices/crashes/crash-log.mts';

const tree = scratchTrees('nitpicker-rust-rules-');

function context(engine: string): RustContext {
  const root = tree({});
  return {
    projectRoot: root,
    liveRoot: root,
    environment: { NITPICKER_ENGINE: engine },
    timeoutMs: 1000,
    targetDirectory: path.join(root, 'target'),
    snapshot: 'head',
  };
}

const LIB: RustSource = {
  path: 'src/lib.rs',
  text: 'fn cut(text: &str, at: usize) -> &str {\n    &text[at..]\n}\n#[cfg(test)]\nmod tests {}\n',
  test: false,
  testLines: [[4, 5]],
};
const TESTS: RustSource = { path: 'tests/cut.rs', text: 'fn t() {}\n', test: true, testLines: [] };

function reporting(
  findings: readonly unknown[],
  calls: string[][],
  handBacks: readonly unknown[] = [],
): EngineRun {
  return eachStep((argumentList) => {
    calls.push([...argumentList]);
    const list = argumentList[argumentList.indexOf('--files') + 1] ?? '';
    calls.push(readFileSync(list, 'utf8').trim().split('\n'));
    writeFileSync(
      argumentList[argumentList.indexOf('--out') + 1] ?? '',
      JSON.stringify({ schemaVersion: 1, findings, handBacks }),
    );
  });
}

const TEST_RULES = ['--rules', [...RUST_TEST_RULE_IDS, '_CertainResult-in-tests'].join(',')];

describe('a file the engine crashed on and handed back', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('does not fail the pass, since the crash is already reported', () => {
    const log = openCrashLog();
    const file = String(log.environment['NITPICKER_ENGINE_CRASHES']);
    writeFileSync(file, `${JSON.stringify({ file: '/project/src/lib.rs' })}\n`);
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', file);
    const run = reporting([], [], [{ file: LIB.path, reason: 'unparsed' }]);

    const findings = rustRuleFindings(context(process.execPath), [LIB], { run });
    log.remove();

    expect(findings).toEqual([]);
  });
});

describe('rustRuleFindings', () => {
  it('runs the engine on the production sources and reports its findings as rust-rules', () => {
    const calls: string[][] = [];
    const given = context(process.execPath);
    const found = [
      {
        file: 'src/lib.rs',
        rule: 'no-unchecked-byte-slice',
        line: 2,
        column: 6,
        message: 'Sliced.',
      },
      {
        file: 'src/lib.rs',
        rule: 'no-unchecked-byte-slice',
        line: 5,
        column: 1,
        message: 'In tests.',
      },
    ];
    const rows = rustRuleFindings(given, [LIB, TESTS], { run: reporting(found, calls) });

    expect(calls[0]).toEqual([
      'rust',
      '--files',
      expect.stringMatching(/files\.txt$/u),
      '--rules',
      [
        ...RUST_PRESET_RULE_IDS.filter((rule) => !RUST_TEST_RULE_IDS.includes(rule)),
        CERTAIN_RESULT,
      ].join(','),
      '--depth',
      '--imports',
      '--out',
      expect.stringMatching(/answer$/u),
    ]);
    expect(calls[1]).toEqual([`${path.join(given.projectRoot, 'src/lib.rs')}\tsrc/lib.rs`]);
    expect(
      rows.map(({ tool, rule, path: file, location }) => [tool, rule, file, location]),
    ).toEqual([['rust-rules', 'no-unchecked-byte-slice', 'src/lib.rs', { line: 2, column: 6 }]]);
    expect(rows[0]?.message).toBe(
      'Sliced. If the code is right as it is, add an exception with a reason to nitpicker.config.json.',
    );
    expect(rows[0]?.identity).toMatch(/^[0-9a-f]+:occurrence:1$/u);
  });

  it('lists an unused public item without failing the run', () => {
    const found = ['no-unused-public-item', 'no-unchecked-byte-slice'].map((rule) => ({
      file: 'src/lib.rs',
      rule,
      line: 1,
      column: 4,
      message: 'Found.',
    }));
    const rows = rustRuleFindings(context(process.execPath), [LIB], { run: reporting(found, []) });

    expect(rows.map(({ rule, classification }) => [rule, classification])).toEqual([
      ['no-unused-public-item', 'descriptive'],
      ['no-unchecked-byte-slice', 'enforceable'],
    ]);
  });

  it('runs the rules on tests on test code that declares a test, uses the temp folder, removes files or runs git', () => {
    const calls: string[][] = [];
    const tests = { ...TESTS, text: 'std::env::temp_dir();\n' };
    const found = [
      {
        file: tests.path,
        rule: 'no-shared-temp-path-in-tests',
        line: 1,
        column: 1,
        message: 'Shared.',
      },
    ];
    const rows = rustRuleFindings(context(process.execPath), [tests], {
      run: reporting(found, calls),
    });

    expect(calls[0]?.slice(3, 5)).toEqual(TEST_RULES);
    expect(rows.map(({ rule, path: file }) => [rule, file])).toEqual([
      ['no-shared-temp-path-in-tests', tests.path],
    ]);
    const declared: string[][] = [];
    rustRuleFindings(
      context(process.execPath),
      [{ ...TESTS, text: '#[tokio::test]\nasync fn t() {}\n' }],
      { run: reporting([], declared) },
    );

    expect(declared[0]?.slice(3, 5)).toEqual(TEST_RULES);
    const helper: string[][] = [];
    rustRuleFindings(
      context(process.execPath),
      [{ ...TESTS, text: 'pub fn git() -> Command {\n    Command::new("/usr/bin/git")\n}\n' }],
      { run: reporting([], helper) },
    );

    expect(helper[0]?.slice(3, 5)).toEqual(TEST_RULES);
    const removing: string[][] = [];
    rustRuleFindings(
      context(process.execPath),
      [{ ...TESTS, text: 'fn clear(dir: &Path) {\n    let _ = fs::remove_dir_all(dir);\n}\n' }],
      { run: reporting([], removing) },
    );

    expect(removing[0]?.slice(3, 5)).toEqual(TEST_RULES);
  });

  it('does not run without the engine, and fails the step when the engine fails', () => {
    const never: EngineRun = () => {
      throw new Error('ran');
    };

    expect(rustRuleFindings(context('off'), [LIB], { run: never })).toEqual([]);
    expect(() =>
      rustRuleFindings(context(process.execPath), [LIB], {
        run: () => ({ status: 2, stderr: 'broken\n' }),
      }),
    ).toThrow('the Rust rules did not run: broken');
    expect(() =>
      rustRuleFindings(context(process.execPath), [LIB], {
        run: () => ({ status: undefined, stderr: '' }),
      }),
    ).toThrow('the engine did not start or timed out');
  });

  it('fails the step for a file the engine handed back, and for a missing report', () => {
    const handedBack = [{ file: 'src/lib.rs', rules: ['*'], reason: 'unparsed' }];

    expect(() =>
      rustRuleFindings(context(process.execPath), [LIB], { run: reporting([], [], handedBack) }),
    ).toThrow('could not check src/lib.rs (unparsed)');
    expect(() =>
      rustRuleFindings(context(process.execPath), [LIB], {
        run: eachStep(() => undefined),
      }),
    ).toThrow('the engine wrote no report');
  });

  it('keeps the findings of the files it read and names the one it could not', () => {
    const found = ['src/lib.rs', 'src/broken.rs'].map((file) => ({
      file,
      rule: 'no-unchecked-byte-slice',
      line: 2,
      column: 1,
      message: 'Sliced.',
    }));
    const handedBack = [{ file: 'src/broken.rs', rules: ['*'], reason: 'unparsed' }];
    const unchecked: string[] = [];

    const rows = rustRuleFindings(
      context(process.execPath),
      [LIB, { ...LIB, path: 'src/broken.rs' }],
      {
        run: reporting(found, [], handedBack),
        onUnchecked: (error) => unchecked.push(error.message),
      },
    );

    expect(rows.map(({ path: file }) => file)).toEqual(['src/lib.rs']);
    expect(unchecked).toEqual([
      'the Rust rules and function limits could not check src/broken.rs (unparsed), ' +
        'so rules that judge all files together stayed quiet',
    ]);
  });

  it('fails the step when the report is not an engine report', () => {
    const notAReport = eachStep((argumentList) => {
      writeFileSync(argumentList[argumentList.indexOf('--out') + 1] ?? '', '{"findings":[]}');
    });

    expect(() => rustRuleFindings(context(process.execPath), [LIB], { run: notAReport })).toThrow(
      'the engine report has no schemaVersion',
    );
  });

  it('identifies a finding whose file or line the sources do not have by its message', () => {
    const at = (file: string, line: number) => ({
      file,
      rule: 'no-unchecked-byte-slice',
      line,
      column: 1,
      message: 'Sliced.',
    });
    const rowsOf = (found: readonly unknown[], sources: readonly RustSource[]) =>
      rustRuleFindings(context(process.execPath), sources, { run: reporting(found, []) }).map(
        ({ identity }) => identity,
      );

    const [unknownFile, pastEnd, blankLine, sameLine] = [
      rowsOf([at('src/other.rs', 2)], [LIB]),
      rowsOf([at('src/lib.rs', 9)], [LIB]),
      rowsOf([at('src/lib.rs', 1)], [{ ...LIB, text: '\n' }]),
      rowsOf([at('src/lib.rs', 2)], [LIB]),
    ];

    expect(unknownFile).toEqual(pastEnd);
    expect(blankLine).toEqual(unknownFile);
    expect(sameLine).not.toEqual(unknownFile);
  });

  it('appends the shallow modules of the report, unless the project excepts them', () => {
    const depth = [
      {
        package: 'shop',
        file: 'src/lib.rs',
        line: 1,
        files: 1,
        interfaceMembers: 4,
        interface: 12,
        implementation: 4,
        bodies: 4,
        thinBodies: 4,
        passThroughs: 4,
        depth: 0.33,
        shallow: true,
      },
    ];
    const run = eachStep((argumentList) => {
      writeFileSync(
        argumentList[argumentList.indexOf('--out') + 1] ?? '',
        JSON.stringify({ schemaVersion: 1, findings: [], handBacks: [], depth }),
      );
    });
    const exceptions = [{ rule: 'shallow-module', paths: [LIB.path], reason: 'facade' }];
    const given = context(process.execPath);
    expect(rustRuleFindings(given, [LIB], { run }).map(({ rule }) => rule)).toEqual([
      'shallow-module',
    ]);
    expect(rustRuleFindings(given, [LIB], { run, policy: { exceptions } })).toEqual([]);
  });

  it('drops rule findings on generated files', () => {
    const pbjson: RustSource = {
      path: 'src/generated/pbjson.rs',
      text: 'pub fn a() {\n    b().unwrap();\n}\n',
      test: false,
      testLines: [],
    };
    const found = [
      {
        file: pbjson.path,
        rule: 'no-unused-public-item',
        line: 1,
        column: 8,
        message: 'Unused.',
      },
      {
        file: pbjson.path,
        rule: CERTAIN_RESULT,
        line: 2,
        column: 5,
        message: 'Certain.',
      },
    ];
    const rows = rustRuleFindings(context(process.execPath), [pbjson], {
      run: reporting(found, []),
    });

    expect(rows).toEqual([]);
  });
});

describe('the rules the preset runs', () => {
  it('leaves out the query-per-item rule until it has no debatable findings', () => {
    const rules = ['no-io-in-loop', 'no-regex-compiled-per-call'];

    expect(rules.map((rule) => RUST_PRESET_RULE_IDS.includes(rule))).toEqual([false, true]);
  });
});
