import { describe, expect, it } from 'vitest';
import { lintFindings } from './lint-findings.mts';
import { RESTRICTION_ON } from '../../catalog/clippy-lints.mts';
import type { Diagnostic, RustSource } from '../rust-types.mts';

const LIBRARY = [
  'pub fn first(values: &[i32]) -> i32 {',
  '    *values.first().unwrap()',
  '}',
  '',
  '#[cfg(test)]',
  'mod tests {',
  '    #[test]',
  '    fn first_value() {',
  '        assert_eq!(super::first(&[1]), "1".parse::<i32>().unwrap());',
  '    }',
  '}',
].join('\n');

const CLIPPY_DOCS = 'https://rust-lang.github.io/rust-clippy/stable/index.html';

const sources = new Map<string, RustSource>([
  ['src/lib.rs', { path: 'src/lib.rs', text: LIBRARY, test: false, testLines: [[5, 11]] }],
  ['tests/api.rs', { path: 'tests/api.rs', text: 'x.unwrap();\n', test: true, testLines: [] }],
  ['src/main.rs', { path: 'src/main.rs', text: 'println!("hi");\n', test: false, testLines: [] }],
  [
    'src/report.rs',
    { path: 'src/report.rs', text: 'println!("hi");\n', test: false, testLines: [] },
  ],
]);
const scope = {
  projectRoot: '/work',
  sources,
  certain: new Set(['src/report.rs:1:5', 'src/lib.rs:9:9']),
};
const binary = { kinds: ['bin'], srcPath: '/work/src/main.rs' };

function lint(
  rule: string,
  file: string,
  line: number,
  extra: Partial<Diagnostic> = {},
): Diagnostic {
  return { tool: 'clippy', rule, file, line, message: `lint ${rule}`, error: false, ...extra };
}

function kept(diagnostics: readonly Diagnostic[]): string[] {
  return lintFindings(diagnostics, scope).map(
    ({ rule, path, location }) => `${rule} ${path}:${String(location?.line)}`,
  );
}

describe('lintFindings', () => {
  it('reports unreachable_pub in library targets only, and says why', () => {
    const rustc = (file: string, line: number, kinds: string[]) =>
      lint('unreachable_pub', file, line, {
        tool: 'rustc',
        target: { kinds, srcPath: `/work/${file}` },
      });
    const diagnostics = [
      rustc('src/lib.rs', 1, ['lib']),
      rustc('src/report.rs', 1, ['bin']),
      lint('unreachable_pub', 'src/main.rs', 1, { tool: 'rustc' }),
    ];

    expect(kept(diagnostics)).toEqual(['unreachable_pub src/lib.rs:1']);
    expect(lintFindings(diagnostics, scope)[0]?.message).toBe(
      'lint unreachable_pub (unreachable_pub). The preset turns this on: nothing outside the library can reach this item, so write `pub(crate)` or `pub(super)` and `pub` keeps meaning public API. If the code is right as it is, add an exception with a reason to nitpicker.config.json.',
    );
  });

  it('reports a lint the project denies wherever it is, since it fails the build', () => {
    const denied = { error: true, level: 'lint' as const };

    expect(
      kept([
        lint('unwrap_used', 'tests/api.rs', 1, denied),
        lint('unwrap_used', 'src/lib.rs', 9, { error: true }),
        lint('expect_used', 'src/lib.rs', 9),
        lint('print_stdout', 'src/main.rs', 1, { ...denied, target: binary }),
      ]),
    ).toEqual([
      'unwrap_used tests/api.rs:1',
      'unwrap_used src/lib.rs:9',
      'print_stdout src/main.rs:1',
    ]);
  });

  it('keeps apart one lint denied by name in one module and by `deny(warnings)` elsewhere', () => {
    expect(
      kept([
        lint('unwrap_used', 'src/lib.rs', 2, { error: true, level: 'lint' }),
        lint('unwrap_used', 'src/lib.rs', 9, { error: true, level: 'warnings' }),
      ]),
    ).toEqual(['unwrap_used src/lib.rs:2']);
  });

  it('leaves out of scope what only `deny(warnings)` turned into an error', () => {
    const raised = { error: true, level: 'warnings' as const };

    expect(
      kept([
        lint('unwrap_used', 'src/lib.rs', 9, raised),
        lint('unwrap_used', 'src/lib.rs', 10, { error: true }),
        lint('unwrap_used', 'src/lib.rs', 2, { error: true }),
      ]),
    ).toEqual(['unwrap_used src/lib.rs:2']);
  });

  it('reports unwrap and expect outside tests only', () => {
    expect(
      kept([
        lint('unwrap_used', 'src/lib.rs', 2),
        lint('unwrap_used', 'src/lib.rs', 9),
        lint('expect_used', 'tests/api.rs', 1),
      ]),
    ).toEqual(['unwrap_used src/lib.rs:2']);
  });

  it('leaves out a result with no failure to answer, unless the project denies the lint', () => {
    const denied = { target: { kinds: ['lib'], srcPath: '/work/src/lib.rs' }, error: true };

    expect(
      kept([
        lint('expect_used', 'src/report.rs', 1, { column: 5 }),
        lint('expect_used', 'src/report.rs', 1, { column: 9 }),
        lint('let_underscore_must_use', 'src/lib.rs', 9, { column: 9 }),
        lint('let_underscore_must_use', 'src/lib.rs', 9, { column: 7 }),
      ]),
    ).toEqual(['expect_used src/report.rs:1', 'let_underscore_must_use src/lib.rs:9']);
    expect(kept([lint('expect_used', 'src/report.rs', 1, { column: 5, ...denied })])).toEqual([
      'expect_used src/report.rs:1',
    ]);
  });

  it("reports printing outside a binary's root file only", () => {
    expect(
      kept([
        lint('print_stdout', 'src/main.rs', 1, { target: binary }),
        lint('print_stdout', 'src/report.rs', 1, { target: binary }),
      ]),
    ).toEqual(['print_stdout src/report.rs:1']);
  });

  it('keeps other lints in tests, and rustc lints everywhere', () => {
    expect(
      kept([
        lint('dbg_macro', 'src/lib.rs', 9),
        lint('unused_variables', 'tests/api.rs', 1, { tool: 'rustc' }),
      ]),
    ).toEqual(['dbg_macro src/lib.rs:9', 'unused_variables tests/api.rs:1']);
  });

  it('reports a diagnostic two targets repeat once, and numbers equal lines apart', () => {
    const findings = lintFindings(
      [
        lint('todo', 'src/report.rs', 1),
        lint('todo', 'src/report.rs', 1),
        lint('todo', 'src/report.rs', 1, { column: 9 }),
      ],
      scope,
    );

    expect(findings.map(({ identity }) => identity.split(':').slice(1).join(':'))).toEqual([
      'occurrence:1',
      'occurrence:2',
    ]);
  });

  it('says why the preset turned a restriction lint on, and links any other lint', () => {
    const [restriction, other] = lintFindings(
      [lint('mem_forget', 'src/report.rs', 1), lint('needless_return', 'src/report.rs', 1)],
      scope,
    );

    const hint =
      'If the code is right as it is, add an exception with a reason to nitpicker.config.json.';
    expect([restriction?.message, other?.message]).toEqual([
      `lint mem_forget (clippy::mem_forget). The preset turns this on: ${RESTRICTION_ON['mem_forget'] ?? ''}. ${hint}`,
      `lint needless_return (clippy::needless_return). See ${CLIPPY_DOCS}#needless_return ${hint}`,
    ]);
  });

  it('passes on the message of a compile error as it is, and links the rustc lint list for rustc lints', () => {
    const [build, rustc] = lintFindings(
      [
        lint('compile-error', 'src/report.rs', 1, { tool: 'build', message: 'does not compile' }),
        lint('unused_mut', 'src/report.rs', 1, { tool: 'rustc' }),
      ],
      scope,
    );

    const hint =
      'If the code is right as it is, add an exception with a reason to nitpicker.config.json.';
    expect([build?.message, rustc?.message]).toEqual([
      'does not compile',
      `lint unused_mut (unused_mut). See https://doc.rust-lang.org/rustc/lints/listing/index.html. ${hint}`,
    ]);
  });

  it('tells apart lines that hold only a comment, and reports a file it has not read', () => {
    const comments = new Map<string, RustSource>([
      ['src/a.rs', { path: 'src/a.rs', text: '// one\n// two\n', test: false, testLines: [] }],
    ]);
    const findings = lintFindings(
      [lint('todo', 'src/a.rs', 1), lint('todo', 'src/a.rs', 2), lint('todo', 'src/gone.rs', 1)],
      { ...scope, sources: comments },
    );

    expect(new Set(findings.map(({ identity }) => identity)).size).toBe(3);
    expect(findings.map(({ path }) => path)).toEqual(['src/a.rs', 'src/a.rs', 'src/gone.rs']);
  });

  it('leaves generated files out of clippy and rustc lints, while keeping compile errors and denied lints', () => {
    const generated = new Map<string, RustSource>([
      [
        'src/generated/pbjson.rs',
        { path: 'src/generated/pbjson.rs', text: 'pub fn a() {}\n', test: false, testLines: [] },
      ],
    ]);
    const findings = lintFindings(
      [
        lint('unwrap_used', 'src/generated/pbjson.rs', 1),
        lint('let_underscore_must_use', 'src/generated/pbjson.rs', 1),
        lint('unreachable_pub', 'src/generated/pbjson.rs', 1, {
          tool: 'rustc',
          target: { kinds: ['lib'], srcPath: '/work/src/lib.rs' },
        }),
        lint('compile-error', 'src/generated/pbjson.rs', 1, {
          tool: 'build',
          message: 'does not compile',
        }),
        lint('unwrap_used', 'src/generated/pbjson.rs', 1, { error: true, level: 'lint' }),
      ],
      { ...scope, sources: generated },
    );

    expect(findings.map(({ tool, rule }) => `${tool}/${rule}`)).toEqual([
      'build/compile-error',
      'clippy/unwrap_used',
    ]);
  });
});
