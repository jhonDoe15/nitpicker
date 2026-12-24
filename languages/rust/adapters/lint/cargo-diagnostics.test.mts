import { describe, expect, it } from 'vitest';
import { cargoDiagnostics } from './cargo-diagnostics.mts';
import { compilerMessage } from '../test-support/cargo-messages.mts';

const roots = { workspaceRoot: '/work', projectRoot: '/work' };

function parsed(...lines: string[]) {
  return cargoDiagnostics(lines.join('\n'), roots).map(({ tool, rule, file, line, message }) => ({
    tool,
    rule,
    file,
    line,
    message,
  }));
}

describe('cargoDiagnostics', () => {
  it('names clippy lints, rustc lints and compile errors by their code', () => {
    expect(
      parsed(
        compilerMessage({
          level: 'warning',
          code: 'clippy::unwrap_used',
          text: 'used `unwrap()` on an `Option` value',
          spans: [{ file: 'src/lib.rs', line: 2 }],
        }),
        compilerMessage({
          level: 'warning',
          code: 'unused_variables',
          text: 'unused variable: `x`',
          spans: [{ file: 'src/lib.rs', line: 3 }],
        }),
        compilerMessage({
          level: 'error',
          code: 'E0308',
          text: 'mismatched types',
          spans: [{ file: 'src/bad.rs', line: 1 }],
        }),
      ),
    ).toEqual([
      {
        tool: 'clippy',
        rule: 'unwrap_used',
        file: 'src/lib.rs',
        line: 2,
        message: 'used `unwrap()` on an `Option` value',
      },
      {
        tool: 'rustc',
        rule: 'unused_variables',
        file: 'src/lib.rs',
        line: 3,
        message: 'unused variable: `x`',
      },
      {
        tool: 'build',
        rule: 'compile-error',
        file: 'src/bad.rs',
        line: 1,
        message:
          'mismatched types. The code does not compile; fix it before anything else is checked.',
      },
    ]);
  });

  it('keeps a lint the project raised to an error as a lint, not a compile error', () => {
    expect(
      parsed(
        compilerMessage({
          level: 'error',
          code: 'clippy::dbg_macro',
          text: 'the `dbg!` macro is intended as a debugging tool',
          spans: [{ file: 'src/lib.rs', line: 4 }],
        }),
      ).map(({ tool, rule }) => `${tool}/${rule}`),
    ).toEqual(['clippy/dbg_macro']);
  });

  it('places a diagnostic inside a macro of another crate at its call site in the project', () => {
    expect(
      parsed(
        compilerMessage({
          level: 'warning',
          code: 'clippy::print_stdout',
          text: 'use of `println!`',
          spans: [
            {
              file: '/rustc/abc/library/std/src/macros.rs',
              line: 140,
              expansion: { file: 'src/report.rs', line: 9 },
            },
          ],
        }),
      ).map(({ file, line }) => `${file}:${String(line)}`),
    ).toEqual(['src/report.rs:9']);
  });

  it('leaves out summaries without a span, other reasons, and files outside the project', () => {
    expect(
      parsed(
        compilerMessage({ level: 'warning', text: '2 warnings emitted', spans: [] }),
        JSON.stringify({ reason: 'compiler-artifact' }),
        'not json at all',
        '{"reason": "compiler-message", cut short',
        compilerMessage({
          level: 'warning',
          code: 'dead_code',
          text: 'function `a` is never used',
          spans: [{ file: '../sibling/src/lib.rs', line: 1 }],
        }),
      ),
    ).toEqual([]);
  });

  it('resolves files against the workspace root when the project is one member', () => {
    const member = cargoDiagnostics(
      compilerMessage({
        level: 'warning',
        code: 'clippy::todo',
        text: '`todo` should not be present in production code',
        spans: [{ file: 'crates/core/src/lib.rs', line: 7 }],
      }),
      { workspaceRoot: '/work', projectRoot: '/work/crates/core' },
    );

    expect(member.map(({ file }) => file)).toEqual(['src/lib.rs']);
  });

  it('skips a span inside the standard macros to the call site in the project', () => {
    expect(
      parsed(
        compilerMessage({
          level: 'warning',
          code: 'clippy::print_stdout',
          text: 'use of `println!`',
          spans: [{ file: '<std macros>', line: 3, expansion: { file: 'src/main.rs', line: 4 } }],
        }),
      ).map(({ file, line }) => `${file}:${String(line)}`),
    ).toEqual(['src/main.rs:4']);
  });

  it('tells a lint the project denies from one that denied warnings raised', () => {
    const denied = (...notes: string[]) =>
      compilerMessage({
        level: 'error',
        code: 'clippy::unwrap_used',
        text: 'used `unwrap()`',
        spans: [{ file: 'src/lib.rs', line: 2 }],
        notes,
      });
    const here = 'the lint level is defined here';
    const output = [
      denied(here),
      denied(here, '`#[deny(clippy::unwrap_used)]` implied by `#[deny(warnings)]`'),
      denied('`-D clippy::unwrap-used` implied by `-D warnings`'),
      denied('`#[deny(clippy::unwrap_used)]` implied by `#[deny(clippy::restriction)]`'),
    ].join('\n');

    expect(cargoDiagnostics(output, roots).map(({ level }) => level)).toEqual([
      'lint',
      'warnings',
      'warnings',
      undefined,
    ]);
  });
});
