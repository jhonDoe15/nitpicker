import { readFile } from 'node:fs/promises';
import { ESLint } from 'eslint';
import { fieldOf, listOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import type { LintMessage, LintResult } from '../../../adapters/oxlint/plan/oxlint-shapes.mts';
import { scriptTolerantParser } from '../../syntax/diagnostics/script-parser.mts';

type ConfigSource = Pick<ESLint, 'calculateConfigForFile'>;
type SourceFile = {
  readonly path: string;
  readonly physicalPath: string;
  readonly body: string;
  readonly rawBody: string;
  readonly bom: boolean;
};
type Parse = (file: SourceFile, options: { readonly languageOptions: unknown }) => unknown;

export type ParseOutcome =
  | { readonly parsed: false; readonly result: LintResult }
  | { readonly parsed: true; readonly file: string };

const BYTE_ORDER_MARK = 0xfeff;

function sourceFile(file: string, text: string): SourceFile {
  const bom = text.charCodeAt(0) === BYTE_ORDER_MARK;
  return { path: file, physicalPath: file, body: bom ? text.slice(1) : text, rawBody: text, bom };
}

function parserOf(language: unknown): Parse | undefined {
  const parse = fieldOf(language, 'parse');
  if (typeof parse !== 'function') {
    return undefined;
  }
  return (file, options) => {
    const parsed: unknown = Reflect.apply(parse, language, [file, options]);
    return parsed;
  };
}

function fatalMessage(error: unknown): LintMessage {
  return {
    ruleId: undefined,
    fatal: true,
    severity: 2,
    message: `Parsing error: ${textOf(fieldOf(error, 'message'))}`,
    line: numberOr(fieldOf(error, 'line'), 0),
    column: numberOr(fieldOf(error, 'column'), 0),
  };
}

export async function parseOutcome(eslint: ConfigSource, file: string): Promise<ParseOutcome> {
  const config: unknown = await eslint.calculateConfigForFile(file);
  const parse = parserOf(fieldOf(config, 'language'));
  if (parse === undefined || fieldOf(config, 'processor') !== undefined) {
    return { parsed: true, file };
  }
  const text = await readFile(file, 'utf8');
  const parsed = parse(sourceFile(file, text), {
    languageOptions: fieldOf(config, 'languageOptions'),
  });
  if (fieldOf(parsed, 'ok') === true) {
    return { parsed: true, file };
  }
  return {
    parsed: false,
    result: { filePath: file, messages: listOf(fieldOf(parsed, 'errors')).map(fatalMessage) },
  };
}

/** Reads files of a project with ESLint's parsers, whose words for a file that does not parse are the ones reported. */
export function parserFor(root: string): (file: string) => Promise<ParseOutcome> {
  const eslint = new ESLint({
    cwd: root,
    overrideConfigFile: true,
    overrideConfig: [{ files: ['**/*.*'], languageOptions: { parser: scriptTolerantParser } }],
  });
  return (file) => parseOutcome(eslint, file);
}
