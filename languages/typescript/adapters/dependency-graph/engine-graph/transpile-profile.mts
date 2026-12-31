import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';

const ES_MODULES: ReadonlySet<unknown> = new Set([6, 7, 99]);
const COMMON_JS_MODULES: ReadonlySet<unknown> = new Set([100, 101, 102, 199]);
const CLASSIC_JSX: ReadonlySet<unknown> = new Set([1, 2, 3]);
const AUTOMATIC_JSX: ReadonlyMap<unknown, string> = new Map([
  [4, 'jsx-runtime'],
  [5, 'jsx-dev-runtime'],
]);
const DEFAULT_IMPORT_SOURCE = 'react';
const ES2022_TARGET = 9;
const ESNEXT_TARGET = 99;

const UNSUPPORTED_OPTIONS = [
  'jsxFactory',
  'jsxFragmentFactory',
  'reactNamespace',
  'preserveValueImports',
  'importsNotUsedAsValues',
];

function formatParts(module: unknown): string[] | undefined {
  if (ES_MODULES.has(module)) {
    return [];
  }
  return COMMON_JS_MODULES.has(module) ? ['cjs'] : undefined;
}

function verbatimParts(verbatim: unknown): string[] | undefined {
  if (verbatim === undefined || verbatim === false) {
    return [];
  }
  return verbatim === true ? ['verbatim'] : undefined;
}

function automaticJsxParts(runtime: string, importSource: unknown): string[] | undefined {
  const source = importSource ?? DEFAULT_IMPORT_SOURCE;
  return typeof source === 'string' && source.length > 0 && !source.includes(',')
    ? ['tsx', `runtime=${source}/${runtime}`, `source=${source}`]
    : undefined;
}

function jsxParts(jsx: unknown, importSource: unknown): string[] | undefined {
  const runtime = AUTOMATIC_JSX.get(jsx);
  if (runtime !== undefined) {
    return automaticJsxParts(runtime, importSource);
  }
  if (importSource !== undefined) {
    return undefined;
  }
  if (jsx === undefined) {
    return [];
  }
  return CLASSIC_JSX.has(jsx) ? ['tsx'] : undefined;
}

function fieldParts(target: unknown): string[] | undefined {
  if (target === undefined) {
    return ['mts-fields'];
  }
  if (typeof target !== 'number') {
    return undefined;
  }
  if (target === ESNEXT_TARGET) {
    return ['fields', 'decorators'];
  }
  return target >= ES2022_TARGET ? ['fields'] : [];
}

function isSet(value: unknown): boolean {
  return value !== undefined && value !== false;
}

function nullParts(options: Readonly<Record<string, unknown>>): string[] {
  const strict = options['strictNullChecks'] ?? options['strict'];
  if (strict === undefined) {
    return [];
  }
  return [strict === true ? 'strict-nulls' : 'loose-nulls'];
}

function decoratorParts(options: Readonly<Record<string, unknown>>): string[] | undefined {
  const lowered = isSet(options['experimentalDecorators']);
  const metadata = isSet(options['emitDecoratorMetadata']);
  if ((lowered || metadata) && isSet(options['importHelpers'])) {
    return undefined;
  }
  if (!lowered) {
    return metadata ? ['legacy-decorators'] : [];
  }
  return metadata ? ['lowered', 'metadata', ...nullParts(options)] : ['lowered'];
}

export function transpileProfile(transpileOptions: unknown): string | undefined {
  const babel = fieldOf(transpileOptions, 'babelConfig');
  const options = fieldsOf(fieldOf(fieldOf(transpileOptions, 'tsConfig'), 'options'));
  if (
    Object.keys(fieldsOf(babel)).length > 0 ||
    UNSUPPORTED_OPTIONS.some((option) => isSet(options[option])) ||
    (options['rewriteRelativeImportExtensions'] !== undefined &&
      options['rewriteRelativeImportExtensions'] !== false)
  ) {
    return undefined;
  }
  const parts = [
    formatParts(options['module']),
    verbatimParts(options['verbatimModuleSyntax']),
    jsxParts(options['jsx'], options['jsxImportSource']),
    fieldParts(options['target']),
    decoratorParts(options),
  ];
  if (!parts.every((part) => part !== undefined)) {
    return undefined;
  }
  const lowered = isSet(options['experimentalDecorators']);
  return parts
    .flat()
    .filter((part) => !(lowered && part === 'decorators'))
    .join(',');
}
