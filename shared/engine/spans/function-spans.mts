import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { addToGroup } from '../../lists/lists.mts';
import type { Environment } from '../../processes/environment.mts';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import { fieldOf, listOf, numberOr, parseJson, textOf } from '../../values/readers.mts';
import { findEngine } from '../engine-binary.mts';
import { engineOutput, isListable } from '../engine-files.mts';
import { runEngineSync } from '../engine-run.mts';

export type FunctionSpan = {
  readonly name: string;
  readonly startLine: number;
  readonly endLine: number;
};

export type SpanReader = (request: Request) => readonly unknown[];

export type SpanCommand = { readonly extensions: readonly string[] } & (
  { readonly command: string; readonly input: 'list' | 'paths' } | { readonly read: SpanReader }
);

export type SpansByFile = ReadonlyMap<string, readonly FunctionSpan[]>;

const TIME_LIMIT_MS = 60_000;

type Request = {
  readonly root: string;
  readonly files: readonly string[];
  readonly environment: Environment;
};

function functionsIn(report: string): readonly unknown[] {
  return listOf(fieldOf(parseJson(readFileSync(report, 'utf8')), 'functions'));
}

function measuredList(
  command: string,
  { root, files, environment }: Request,
): readonly unknown[] | undefined {
  const listed = files
    .map((display) => ({ path: path.join(root, display), display }))
    .filter(isListable);
  return engineOutput(command, { files: listed, environment }, functionsIn);
}

function measuredPaths(command: string, { root, files, environment }: Request): readonly unknown[] {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-spans-'));
  const report = path.join(folder, 'functions.json');
  const sources = files.map((file) => path.join(root, file)).filter((file) => existsSync(file));
  const flags = ['--structure', report, '--classes', path.join(folder, 'classes.json')];
  try {
    const { status } = runEngineSync([command, ...flags, '--project', root, ...sources], {
      binary: findEngine(environment),
      timeoutMs: TIME_LIMIT_MS,
    });
    return status === 0 && existsSync(report) ? functionsIn(report) : [];
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

function spanOf(entry: unknown): FunctionSpan {
  return {
    name: textOf(fieldOf(entry, 'name') ?? fieldOf(entry, 'function')),
    startLine: numberOr(fieldOf(entry, 'start'), 0),
    endLine: numberOr(fieldOf(entry, 'end'), 0),
  };
}

function readSafely(read: SpanReader, request: Request): readonly unknown[] {
  try {
    return read(request);
  } catch {
    return [];
  }
}

function measured(source: SpanCommand, request: Request): readonly unknown[] {
  if ('read' in source) {
    return readSafely(source.read, request);
  }
  const { command, input } = source;
  return input === 'list'
    ? (measuredList(command, request) ?? [])
    : measuredPaths(command, request);
}

export function functionSpans(
  files: readonly string[],
  { commands, ...request }: Omit<Request, 'files'> & { readonly commands: readonly SpanCommand[] },
): SpansByFile {
  const spans = new Map<string, FunctionSpan[]>();
  for (const command of commands) {
    const own = files.filter((file) => command.extensions.includes(path.extname(file)));
    const functions = own.length === 0 ? [] : measured(command, { ...request, files: own });
    for (const entry of functions) {
      addToGroup(spans, textOf(fieldOf(entry, 'file') ?? fieldOf(entry, 'source')), spanOf(entry));
    }
  }
  return spans;
}

function isWider(left: FunctionSpan, right: FunctionSpan): boolean {
  return (
    left.startLine < right.startLine ||
    (left.startLine === right.startLine && left.endLine > right.endLine)
  );
}

export function outermostSpan(
  spans: readonly FunctionSpan[],
  line: number,
): FunctionSpan | undefined {
  return spans
    .filter(({ startLine, endLine }) => startLine <= line && line <= endLine)
    .reduce<FunctionSpan | undefined>(
      (widest, span) => (widest === undefined || isWider(span, widest) ? span : widest),
      undefined,
    );
}
