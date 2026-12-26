export type ProductionScope = { readonly react: boolean; readonly routeHandlers: boolean };

const CAMEL_CASE = 'camelCase';
const PASCAL_CASE = 'PascalCase';
const UPPER_CASE = 'UPPER_CASE';
const DESTRUCTURED_FORMATS = [CAMEL_CASE, PASCAL_CASE, UPPER_CASE, 'snake_case'];

function withReactFormat(formats: readonly string[], react: boolean): readonly string[] {
  return react ? [...formats, PASCAL_CASE] : formats;
}

const ROUTE_HANDLER_FRAMEWORKS = new Set(['next', '@sveltejs/kit', 'astro', '@solidjs/start']);

export function usesRouteHandlerFramework(dependencyNames: readonly string[]): boolean {
  return dependencyNames.some((name) => ROUTE_HANDLER_FRAMEWORKS.has(name));
}

const routeHandlerNames = {
  selector: 'function',
  modifiers: ['exported'],
  filter: { regex: '^(?:GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS)$', match: true },
  format: [UPPER_CASE],
};

export function namingConvention({
  react,
  routeHandlers,
}: ProductionScope): ['error', ...object[]] {
  const underscores = 'allowSingleOrDouble';
  return [
    'error',
    ...(routeHandlers ? [routeHandlerNames] : []),
    { selector: 'typeLike', format: [PASCAL_CASE] },
    {
      selector: 'function',
      format: withReactFormat([CAMEL_CASE], react),
      leadingUnderscore: underscores,
    },
    {
      selector: ['variable', 'parameter'],
      modifiers: ['destructured'],
      format: DESTRUCTURED_FORMATS,
    },
    {
      selector: 'variable',
      format: withReactFormat([CAMEL_CASE, UPPER_CASE], react),
      leadingUnderscore: underscores,
    },
    { selector: 'parameter', format: [CAMEL_CASE], leadingUnderscore: underscores },
  ];
}
