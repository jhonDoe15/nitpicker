import { fieldOf } from '../../../../../../shared/values/readers.mts';

const JSON_STRINGIFY =
  "CallExpression[callee.object.name='JSON'][callee.property.name='stringify']";
const REACT_NULL_HOST =
  'CallExpression:matches([callee.name=/^(useRef|createContext)$/], [callee.property.name=/^(useRef|createContext)$/])';
const NULL_LITERAL = [
  "Literal[raw='null']",
  ':not(BinaryExpression[operator=/^[!=]==$/] > Literal)',
  `:not(${JSON_STRINGIFY} > Literal)`,
  `:not(${JSON_STRINGIFY} :matches(Property, ArrayExpression, ConditionalExpression, LogicalExpression) > Literal)`,
].join('');
const MODULE_AUGMENTATION =
  ":matches(TSModuleDeclaration[declare=true][id.type='Literal'], TSModuleDeclaration[declare=true][kind='global'])";

export const SYNTAX_BAN_SELECTORS: ReadonlyMap<string, string> = new Map([
  ['CallExpression[callee.property.name=/^(then|catch|finally)$/]', 'promise-chain'],
  [
    `ExportDefaultDeclaration:not(${MODULE_AUGMENTATION} ExportDefaultDeclaration)`,
    'default-export-declaration',
  ],
  ["ExportSpecifier[exported.name='default']", 'default-export-specifier'],
  [NULL_LITERAL, 'null-literal'],
  [`${NULL_LITERAL}:not(${REACT_NULL_HOST} > Literal)`, 'null-literal-react'],
  ['TSNullKeyword', 'null-type'],
  [
    `TSNullKeyword:not(${REACT_NULL_HOST} > TSTypeParameterInstantiation TSNullKeyword)`,
    'null-type-react',
  ],
]);

function selectorKind(option: unknown): string | undefined {
  const selector = fieldOf(option, 'selector');
  return typeof selector === 'string' ? SYNTAX_BAN_SELECTORS.get(selector) : undefined;
}

export function knownSelectors(options: readonly unknown[]): boolean {
  return options.every((option) => selectorKind(option) !== undefined);
}

export function syntaxBanFacts(
  _filename: string,
  options: readonly unknown[],
): Record<string, string> {
  const bans = new Map(
    options.map((option) => [selectorKind(option), String(fieldOf(option, 'message'))]),
  );
  return { bans: JSON.stringify([...bans]) };
}
