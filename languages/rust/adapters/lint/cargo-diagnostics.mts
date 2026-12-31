import path from 'node:path';
import {
  COMPILE_ERROR_RULE,
  COMPILE_ERROR_TOOL,
  compileErrorMessage,
} from '../../../../shared/rules/finding-parts.mts';
import { valueOr } from '../../../../shared/values/attempt/attempt.mts';
import { fieldOf, listOf, parseJson, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { projectRelative } from '../execution/project-paths.mts';
import type { CargoTarget, Diagnostic, LintLevelSource } from '../rust-types.mts';

type Span = {
  readonly file: string;
  readonly line: number;
  readonly column: number;
  readonly primary: boolean;
  readonly expansion: unknown;
};

const COMPILER_MESSAGE = 'compiler-message';
const CLIPPY_PREFIX = 'clippy::';
const ERROR_CODE = /^E\d{4}$/u;
const MESSAGE = 'message';
const LEVEL = 'level';
const ERROR = 'error';
const LEVEL_SET_HERE = 'the lint level is defined here';
const FROM_WARNINGS = /implied by `(?:#\[(?:deny|forbid)\(warnings\)\]|-[DF] warnings)`/u;

function parseLine(line: string): unknown {
  return line.startsWith('{') ? valueOr(() => parseJson(line), undefined) : undefined;
}

function spanOf(value: unknown): Span {
  return {
    file: textOf(fieldOf(value, 'file_name')),
    line: Number(fieldOf(value, 'line_start')),
    column: Number(fieldOf(value, 'column_start')),
    primary: fieldOf(value, 'is_primary') === true,
    expansion: fieldOf(value, 'expansion'),
  };
}

function expansionChain(span: Span): Span[] {
  const chain = [span];
  for (const current of chain) {
    const callSite = fieldOf(current.expansion, 'span');
    if (callSite !== undefined) {
      chain.push(spanOf(callSite));
    }
  }
  return chain;
}

function locate(
  span: Span,
  roots: { workspaceRoot: string; projectRoot: string },
): { file: string; line: number; column: number } | undefined {
  for (const current of expansionChain(span)) {
    const file = current.file.startsWith('<')
      ? undefined
      : projectRelative(roots.projectRoot, path.resolve(roots.workspaceRoot, current.file));
    if (file !== undefined && Number.isInteger(current.line)) {
      return { file, line: current.line, column: current.column };
    }
  }
  return undefined;
}

function toolAndRule(message: unknown): { tool: string; rule: string } | undefined {
  const code = textOf(fieldOf(fieldOf(message, 'code'), 'code') ?? '');
  const level = textOf(fieldOf(message, LEVEL));
  if (code.startsWith(CLIPPY_PREFIX)) {
    return { tool: 'clippy', rule: code.slice(CLIPPY_PREFIX.length) };
  }
  if (code !== '' && !ERROR_CODE.test(code)) {
    return { tool: 'rustc', rule: code };
  }
  return level === ERROR ? { tool: COMPILE_ERROR_TOOL, rule: COMPILE_ERROR_RULE } : undefined;
}

function targetOf(entry: unknown): CargoTarget {
  const target = fieldOf(entry, 'target');
  return { kinds: textsOf(fieldOf(target, 'kind')), srcPath: textOf(fieldOf(target, 'src_path')) };
}

function levelSource(message: unknown): LintLevelSource | undefined {
  const notes = listOf(fieldOf(message, 'children')).map((child) =>
    textOf(fieldOf(child, MESSAGE)),
  );
  if (notes.some((note) => FROM_WARNINGS.test(note))) {
    return 'warnings';
  }
  return notes.includes(LEVEL_SET_HERE) ? 'lint' : undefined;
}

function diagnosticOf(
  entry: unknown,
  roots: { workspaceRoot: string; projectRoot: string },
): Diagnostic | undefined {
  const message = fieldOf(entry, MESSAGE);
  const named = toolAndRule(message);
  const spans = listOf(fieldOf(message, 'spans')).map(spanOf);
  const primary = spans.find((span) => span.primary) ?? spans[0];
  const location = primary === undefined ? undefined : locate(primary, roots);
  if (named === undefined || location === undefined) {
    return undefined;
  }
  const text = textOf(fieldOf(message, MESSAGE));
  const level = levelSource(message);
  return {
    ...named,
    ...location,
    message: named.tool === COMPILE_ERROR_TOOL ? compileErrorMessage(text) : text,
    error: textOf(fieldOf(message, LEVEL)) === ERROR,
    target: targetOf(entry),
    ...(level === undefined ? {} : { level }),
  };
}

/** Diagnostics from `cargo ... --message-format=json` output, inside the project only. */
export function cargoDiagnostics(
  output: string,
  roots: { workspaceRoot: string; projectRoot: string },
  compiles?: (manifestPath: string, targetKinds: readonly string[]) => boolean,
): Diagnostic[] {
  return output.split(/\r?\n/u).flatMap((line) => {
    const entry = parseLine(line);
    if (textOf(fieldOf(entry, 'reason') ?? '') !== COMPILER_MESSAGE) {
      return [];
    }
    const manifest = textOf(fieldOf(entry, 'manifest_path') ?? '');
    if (compiles !== undefined && !compiles(manifest, targetOf(entry).kinds)) {
      return [];
    }
    const diagnostic = diagnosticOf(entry, roots);
    return diagnostic === undefined ? [] : [diagnostic];
  });
}

/** Whether cargo reported why a unit failed: at least one error of it, and each one inside the project. */
export function reportedInside(
  output: string,
  unit: { readonly manifestPath: string; readonly kind: string; readonly name: string },
  roots: { workspaceRoot: string; projectRoot: string },
): boolean {
  const errors = output.split(/\r?\n/u).flatMap((line) => {
    const entry = parseLine(line);
    const target = fieldOf(entry, 'target');
    const message = fieldOf(entry, MESSAGE);
    const ofUnit =
      textOf(fieldOf(entry, 'reason') ?? '') === COMPILER_MESSAGE &&
      textOf(fieldOf(entry, 'manifest_path') ?? '') === unit.manifestPath &&
      targetOf(entry).kinds.includes(unit.kind) &&
      (unit.name === '' || textOf(fieldOf(target, 'name')) === unit.name);
    const level = textOf(fieldOf(message, LEVEL) ?? '');
    const failed = level.startsWith(ERROR) && listOf(fieldOf(message, 'spans')).length > 0;
    return ofUnit && (failed || level.startsWith(`${ERROR}:`)) ? [entry] : [];
  });
  return errors.length > 0 && errors.every((entry) => diagnosticOf(entry, roots) !== undefined);
}
