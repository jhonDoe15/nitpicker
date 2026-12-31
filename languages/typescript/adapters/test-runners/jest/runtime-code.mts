import { createRequire } from 'node:module';
import path from 'node:path';
import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';

type Instrumenter = {
  instrumentSync(text: string, file: string): string;
  lastFileCoverage(): unknown;
};
type InstrumentApi = { createInstrumenter(options: object): Instrumenter };

const PARSER_PLUGINS = ['typescript', 'decorators-legacy', 'decoratorAutoAccessors'];
const JSX_EXTENSIONS: ReadonlySet<string> = new Set(['.tsx', '.js', '.jsx', '.mjs', '.cjs']);
const COUNTERS = ['statementMap', 'fnMap', 'branchMap'];
const require = createRequire(import.meta.url);

function isInstrumentApi(value: unknown): value is InstrumentApi {
  return typeof value === 'object' && value !== null && 'createInstrumenter' in value;
}

export function checkedInstrumentApi(api: unknown): InstrumentApi {
  if (!isInstrumentApi(api)) {
    throw new TypeError('The Istanbul instrumenter does not load');
  }
  return api;
}

export function hasMeasurableCode(
  file: string,
  text: string,
  api: unknown = require('istanbul-lib-instrument'),
): boolean {
  const jsx = JSX_EXTENSIONS.has(path.extname(file)) ? ['jsx'] : [];
  const instrumenter = checkedInstrumentApi(api).createInstrumenter({
    esModules: true,
    parserPlugins: [...PARSER_PLUGINS, ...jsx],
  });
  try {
    instrumenter.instrumentSync(text, file);
  } catch (error) {
    if (error instanceof SyntaxError) {
      return true;
    }
    throw error;
  }
  const coverage = instrumenter.lastFileCoverage();
  return COUNTERS.some((counter) => Object.keys(fieldsOf(fieldOf(coverage, counter))).length > 0);
}
