import { SYNTAX_EXCEPTION_HINT } from '../rule-hints.mts';
import type { StrictOptions } from '../typed/config-types.mts';
import {
  nestClassExclusions,
  nestClassMessage,
  nestExceptionSuperclass,
} from '../nest/nest-forms.mts';

type FrameworkScope = Pick<StrictOptions, 'react' | 'nest'>;

type Selector = { readonly selector: string; readonly message: string };

const nonErrorSuperclass =
  ':not([superClass.name=/Error$/]):not([superClass.property.name=/Error$/])';
const nonComponentSuperclass =
  ':not([superClass.name=/^(Pure)?Component$/]):not([superClass.property.name=/^(Pure)?Component$/])';

function classSelectorExcluding(superclasses: string): string {
  return `ClassDeclaration${superclasses}, ClassExpression${superclasses}`;
}

const classSelector = {
  selector: classSelectorExcluding(nonErrorSuperclass),
  message:
    'Classes are only for `Error` subclasses (`class NameError extends Error`). Use a `type` for data and `function` declarations for behavior; construct dependencies in the composition root.',
};

function frameworkClassSelector({ react, nest }: FrameworkScope): Selector {
  const component = react ? nonComponentSuperclass : '';
  const nestForms = nest ? `${nestExceptionSuperclass}${nestClassExclusions}` : '';
  return {
    message: nest ? nestClassMessage : classSelector.message,
    selector: classSelectorExcluding(`${nonErrorSuperclass}${component}${nestForms}`),
  };
}

const otherJumps = ':matches(ThrowStatement, ContinueStatement, BreakStatement)';

const bindings =
  ":matches(VariableDeclaration[kind!='var'], ClassDeclaration, FunctionDeclaration, TSTypeAliasDeclaration, TSInterfaceDeclaration, TSEnumDeclaration)";

const removableElse = `IfStatement[alternate]:not(IfStatement > IfStatement.alternate):not(:has(> BlockStatement.alternate:has(> ${bindings})))`;

const declarationSelectors = [
  {
    selector: 'TSEnumDeclaration',
    message:
      "Do not declare an `enum`. Use a union of string literals: `type Mode = 'read' | 'write'`.",
  },
  {
    selector: "TSModuleDeclaration[kind=/^(namespace|module)$/][id.type='Identifier']",
    message:
      'Do not declare a `namespace`. Put the declarations in their own module and use named exports.',
  },
  classSelector,
  {
    selector: "VariableDeclarator[id.type='Identifier'] > ArrowFunctionExpression.init",
    message:
      'Declare named functions with the `function` keyword (`function name() {}`). Arrow functions are only for inline callbacks.',
  },
  {
    selector: "VariableDeclarator[id.type='Identifier'] > FunctionExpression.init",
    message:
      'Declare named functions with the `function` keyword (`function name() {}`), not a function expression assigned to a variable.',
  },
  {
    selector: `${removableElse} > BlockStatement.consequent > ReturnStatement:last-child`,
    message:
      'Return early instead of using `else` after `return`: remove the `else` and put the remaining code after the `if` block.',
  },
  {
    selector: `${removableElse} > ReturnStatement.consequent`,
    message:
      'Return early instead of using `else` after `return`: remove the `else` and put the remaining code after the `if` statement.',
  },
  {
    selector: `${removableElse} > BlockStatement.consequent > ${otherJumps}:last-child`,
    message:
      'Leave early instead of using `else` after `throw`, `continue` or `break`: remove the `else` and put the remaining code after the `if` block.',
  },
  {
    selector: `${removableElse} > ${otherJumps}.consequent`,
    message:
      'Leave early instead of using `else` after `throw`, `continue` or `break`: remove the `else` and put the remaining code after the `if` statement.',
  },
  {
    selector: 'ConditionalExpression > ConditionalExpression',
    message:
      'Do not nest ternaries. Use early returns, a lookup object keyed by the value, or one `const` per branch.',
  },
];

export function declarationSelectorsFor({ react, nest }: FrameworkScope = {}): Selector[] {
  return declarationSelectors.map((entry) =>
    (react || nest) && entry === classSelector ? frameworkClassSelector({ react, nest }) : entry,
  );
}

const moduleAugmentation =
  ":matches(TSModuleDeclaration[declare=true][id.type='Literal'], TSModuleDeclaration[declare=true][kind='global'])";
const moduleStatements = [
  'ImportDeclaration',
  'ExportNamedDeclaration',
  'ExportDefaultDeclaration',
  'ExportAllDeclaration',
  'TSExportAssignment',
]
  .map((statement) => `> ${statement}`)
  .join(', ');
const scriptFile = `Program:not(:has(${moduleStatements}))`;

export const defaultExportSelectors = [
  {
    selector: `ExportDefaultDeclaration:not(${moduleAugmentation} ExportDefaultDeclaration)`,
    message: `Use a named export (\`export function name() {}\` or \`export const name = ...\`). Default exports are only allowed in config files, \`declare module\` blocks and the framework files that need one (Next.js routes, Storybook stories, Expo Router screens).${SYNTAX_EXCEPTION_HINT}`,
  },
  {
    selector: "ExportSpecifier[exported.name='default']",
    message: `Use a named export (\`export { name }\`). Default exports are only allowed in config files and in the framework files that need one (Next.js routes, Storybook stories, Expo Router screens).${SYNTAX_EXCEPTION_HINT}`,
  },
];

export const moduleSurfaceSelectors = [
  {
    selector: 'ExportAllDeclaration',
    message:
      "List the public names: `export { name } from './module.js'`. `export *` makes every internal export public. An exception fits only when it is deliberate.",
  },
];

export const typeDefinitionSelectors = [
  {
    selector: `TSInterfaceDeclaration:not(${moduleAugmentation} TSInterfaceDeclaration):not(${scriptFile} > TSInterfaceDeclaration)`,
    message:
      'Use a `type` instead of an `interface`: `type Shape = { size: number }`. Only a `declare module` or `declare global` augmentation, or a global declaration file without imports or exports, may declare an `interface`.',
  },
];

export const typedDeclarationRules = {
  '@typescript-eslint/switch-exhaustiveness-check': [
    'error',
    { considerDefaultExhaustiveForUnions: false, requireDefaultForNonUnion: true },
  ],
};
