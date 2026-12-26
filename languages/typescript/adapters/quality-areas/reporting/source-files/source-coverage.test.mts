import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { testOptions } from '../../../test-runners/test-support/test-options.mts';
import {
  COVERAGE_REPORT_PATH,
  coverageReportProblem,
  readCoverageFindings,
} from './coverage-report.mts';

const TOOL_ERROR = 'tool-error';
const roots: string[] = [];
afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function fileCoverage(file: string) {
  return {
    path: file,
    b: { '0': [1, 0] },
    branchMap: { '0': { loc: { start: { line: 1 } } } },
  };
}

describe('coverage findings of a package with its code at the project root', () => {
  it('reports source files only, not config files, tests, examples or output', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-root-coverage-'));
    roots.push(root);
    const files = [
      'index.js',
      'lib/x.js',
      'eslint.config.js',
      'Gruntfile.js',
      'webpack.config.js',
      'test/helpers/setup.js',
      'examples/demo.js',
      'public/bundle.js',
    ];
    for (const file of files) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), 'exports.value = 1;\n');
    }
    const report = Object.fromEntries(
      files.map((file) => [path.join(root, file), fileCoverage(path.join(root, file))]),
    );
    mkdirSync(path.join(root, path.dirname(COVERAGE_REPORT_PATH)), { recursive: true });
    writeFileSync(path.join(root, COVERAGE_REPORT_PATH), JSON.stringify(report));
    const policy = path.join(root, 'policy.json');
    writeFileSync(policy, JSON.stringify({ preset: 'javascript', layout: { sourceRoots: ['.'] } }));
    vi.stubEnv('NITPICKER_POLICY', policy);

    const findings = readCoverageFindings(testOptions({ projectRoot: root }), {});

    expect([...new Set(findings.map((finding) => finding.path))].sort()).toEqual([
      'index.js',
      'lib/x.js',
    ]);
  });
});

describe('coverage findings of a fallback that can never run', () => {
  it('does not count it, and still counts one that can', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-fallback-coverage-'));
    roots.push(root);
    const lines = ["text.split('/')[0] ?? '';", "text.split('/')[1] ?? '';"];
    const file = path.join(root, 'src/parts.ts');
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, lines.join('\n'));
    const branches = lines.map((text, index) => ({
      type: 'binary-expr',
      loc: { start: { line: index + 1, column: 0 } },
      locations: [0, text.lastIndexOf("'';")].map((column) => ({
        start: { line: index + 1, column },
      })),
    }));
    const coverage = {
      [file]: { b: { 0: [1, 0], 1: [1, 0] }, branchMap: Object.fromEntries(branches.entries()) },
    };
    mkdirSync(path.join(root, path.dirname(COVERAGE_REPORT_PATH)), { recursive: true });
    writeFileSync(path.join(root, COVERAGE_REPORT_PATH), JSON.stringify(coverage));

    const missed = readCoverageFindings(testOptions({ projectRoot: root }), {})
      .filter(({ rule }) => rule === 'changed-branch-coverage')
      .map(({ message }) => /Not taken: (.*?)\./u.exec(message)?.[1]);

    expect(missed).toEqual(['the right side of ?? at 2:23']);
  });
});

describe('a coverage report that is not an object', () => {
  it('is rejected before any finding is read', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-null-coverage-'));
    roots.push(root);
    mkdirSync(path.join(root, path.dirname(COVERAGE_REPORT_PATH)), { recursive: true });
    writeFileSync(path.join(root, COVERAGE_REPORT_PATH), 'null');

    expect(() => readCoverageFindings(testOptions({ projectRoot: root }), {})).toThrow(
      new TypeError('The coverage report is not an object'),
    );
  });
});

describe('a coverage report that is not valid JSON', () => {
  it('is reported as a tool error by the findings and by the report check', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-truncated-coverage-'));
    roots.push(root);
    mkdirSync(path.join(root, path.dirname(COVERAGE_REPORT_PATH)), { recursive: true });
    writeFileSync(path.join(root, COVERAGE_REPORT_PATH), '{"a": {"b"');
    const options = testOptions({ projectRoot: root });
    const expected = {
      rule: TOOL_ERROR,
      identity: TOOL_ERROR,
      classification: TOOL_ERROR,
      path: COVERAGE_REPORT_PATH,
      message:
        'The coverage report is not valid JSON. Check the coverage provider and regenerate the report.',
    };

    expect(
      readCoverageFindings(options, {}).map((finding) => ({
        rule: finding.rule,
        identity: finding.identity,
        classification: finding.classification,
        path: finding.path,
        message: finding.message,
      })),
    ).toEqual([expected]);
    expect(coverageReportProblem(options)?.message).toBe(expected.message);
  });
});
