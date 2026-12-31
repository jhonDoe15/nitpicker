import { createRequire } from 'node:module';
import path from 'node:path';
import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';

const PARSER_PLUGINS = ['typescript', 'decorators-legacy'];
const JSX_EXTENSIONS: ReadonlySet<string> = new Set(['.tsx', '.js', '.jsx', '.mjs', '.cjs']);
const COUNTERS = ['statementMap', 'fnMap', 'branchMap'];

function instrumented(file: string, text: string): unknown {
  const load: (name: string) => unknown = createRequire(import.meta.url);
  const create = fieldOf(load('istanbul-lib-instrument'), 'createInstrumenter');
  if (typeof create !== 'function') {
    throw new TypeError('istanbul-lib-instrument has no createInstrumenter');
  }
  const jsx = JSX_EXTENSIONS.has(path.extname(file)) ? ['jsx'] : [];
  const instrumenter: unknown = Reflect.apply(create, undefined, [
    { esModules: true, parserPlugins: [...PARSER_PLUGINS, ...jsx] },
  ]);
  const instrument = fieldOf(instrumenter, 'instrumentSync');
  const lastCoverage = fieldOf(instrumenter, 'lastFileCoverage');
  if (typeof instrument !== 'function' || typeof lastCoverage !== 'function') {
    throw new TypeError('The istanbul instrumenter cannot report what it counts');
  }
  Reflect.apply(instrument, instrumenter, [text, file]);
  return Reflect.apply(lastCoverage, instrumenter, []);
}

export function hasMeasurableCode(file: string, text: string): boolean {
  const coverage = instrumented(file, text);
  return COUNTERS.some((counter) => Object.keys(fieldsOf(fieldOf(coverage, counter))).length > 0);
}
