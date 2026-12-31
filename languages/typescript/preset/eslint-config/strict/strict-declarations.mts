import { SYNTAX_EXCEPTION_HINT } from '../rule-hints.mts';

const moduleAugmentation =
  ":matches(TSModuleDeclaration[declare=true][id.type='Literal'], TSModuleDeclaration[declare=true][kind='global'])";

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
