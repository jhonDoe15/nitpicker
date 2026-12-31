import path from 'node:path';
import { formatAgnosticText } from '../../../../shared/source-text/format-tokens.mts';
import { hash, occurrenceCounter } from '../../../../shared/rules/finding-parts.mts';
import {
  LIBRARY_ONLY,
  OUTSIDE_ENTRY_POINTS,
  OUTSIDE_TESTS,
  RESTRICTION_ON,
  RUSTC_ON,
} from '../../catalog/clippy-lints.mts';
import { asksForCertain } from '../rules/certain-results/certain-results.mts';
import { isGeneratedRust, isTestLine } from '../structure/rust-sources.mts';
import { projectDenials } from './denied-lints.mts';
import type { Diagnostic, FindingRow, RustSource } from '../rust-types.mts';

const ENTRY_KINDS = new Set(['bin', 'example', 'custom-build']);
const LIBRARY_KINDS = new Set(['lib', 'rlib', 'dylib', 'cdylib', 'staticlib']);
const LINE_REFERENCE = /\d+/gu;
const CLIPPY = 'clippy';
const CLIPPY_DOCS = 'https://rust-lang.github.io/rust-clippy/stable/index.html';
const RUSTC_DOCS = 'https://doc.rust-lang.org/rustc/lints/listing/index.html';
const EXCEPTION_HINT =
  'If the code is right as it is, add an exception with a reason to nitpicker.config.json.';

function shownMessage({ tool, rule, message }: Diagnostic): string {
  if (tool === CLIPPY) {
    const reason = RESTRICTION_ON[rule];
    const why =
      reason === undefined ? `See ${CLIPPY_DOCS}#${rule}` : `The preset turns this on: ${reason}.`;
    return `${message} (clippy::${rule}). ${why} ${EXCEPTION_HINT}`;
  }
  if (tool !== 'rustc') {
    return message;
  }
  const reason = RUSTC_ON[rule];
  const why = reason === undefined ? `See ${RUSTC_DOCS}` : `The preset turns this on: ${reason}`;
  return `${message} (${rule}). ${why}. ${EXCEPTION_HINT}`;
}

type Scope = {
  readonly projectRoot: string;
  readonly sources: ReadonlyMap<string, RustSource>;
  readonly certain: ReadonlySet<string>;
};

function isEntryPoint(diagnostic: Diagnostic, projectRoot: string): boolean {
  const target = diagnostic.target;
  return (
    target !== undefined &&
    target.kinds.some((kind) => ENTRY_KINDS.has(kind)) &&
    path.resolve(target.srcPath) === path.resolve(projectRoot, diagnostic.file)
  );
}

function inTests(diagnostic: Diagnostic, sources: ReadonlyMap<string, RustSource>): boolean {
  const source = sources.get(diagnostic.file);
  return source !== undefined && isTestLine(source, diagnostic.line);
}

function inLibrary(diagnostic: Diagnostic): boolean {
  return diagnostic.target?.kinds.some((kind) => LIBRARY_KINDS.has(kind)) === true;
}

function inGenerated(diagnostic: Diagnostic, sources: ReadonlyMap<string, RustSource>): boolean {
  const source = sources.get(diagnostic.file);
  return source !== undefined && isGeneratedRust(source);
}

function clippyInScope(diagnostic: Diagnostic, { projectRoot, sources, certain }: Scope): boolean {
  if (asksForCertain(diagnostic, certain)) {
    return false;
  }
  if (OUTSIDE_TESTS.includes(diagnostic.rule) && inTests(diagnostic, sources)) {
    return false;
  }
  return !(OUTSIDE_ENTRY_POINTS.includes(diagnostic.rule) && isEntryPoint(diagnostic, projectRoot));
}

function inScope(diagnostic: Diagnostic, scope: Scope): boolean {
  if (diagnostic.tool === 'build') {
    return true;
  }
  if (inGenerated(diagnostic, scope.sources)) {
    return false;
  }
  if (LIBRARY_ONLY.includes(diagnostic.rule)) {
    return inLibrary(diagnostic);
  }
  return diagnostic.tool !== CLIPPY || clippyInScope(diagnostic, scope);
}

function lineText(sources: ReadonlyMap<string, RustSource>, file: string, line: number): string {
  const text = sources.get(file)?.text.split(/\r?\n/u)[line - 1] ?? '';
  return formatAgnosticText(text, file) || text.trim();
}

/** Findings for the diagnostics in scope, one per distinct diagnostic, identified by line content. */
export function lintFindings(diagnostics: readonly Diagnostic[], scope: Scope): FindingRow[] {
  const nextOccurrence = occurrenceCounter();
  const seen = new Set<string>();
  const isDenied = projectDenials(diagnostics);
  return diagnostics
    .filter((diagnostic) => isDenied(diagnostic) || inScope(diagnostic, scope))
    .flatMap((diagnostic) => {
      const { tool, rule, file, line, column, message } = diagnostic;
      const exact = JSON.stringify([tool, rule, file, line, column, message]);
      if (seen.has(exact)) {
        return [];
      }
      seen.add(exact);
      const subject = hash(
        `${message.replace(LINE_REFERENCE, '')}\0${lineText(scope.sources, file, line)}`,
      );
      const occurrence = nextOccurrence(JSON.stringify([tool, rule, file, subject]));
      return [
        {
          tool,
          rule,
          path: file,
          identity: `${subject}:occurrence:${String(occurrence)}`,
          message: shownMessage(diagnostic),
          classification: 'enforceable',
          location: column === undefined ? { line } : { line, column },
        },
      ];
    });
}
