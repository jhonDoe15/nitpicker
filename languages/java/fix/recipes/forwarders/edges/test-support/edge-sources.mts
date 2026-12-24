import { recipeProject } from '../../../source/test-support/recipe-project.mts';

export const RULE = 'pmd/StaticForwardingWrapper';
export const SHIM_RULE = 'pmd/CompatibilityShim';
export const FACADE = 'src/main/java/shop/Facade.java';
export const STRINGS = 'src/main/java/shop/Strings.java';
export const CALLER = 'src/main/java/web/Page.java';

export const TARGET = `package shop;

final class Strings {
  static String trim(String text) {
    return text.strip();
  }
}
`;

export const WRAPPER = `  static String trim(String text) {
    return Strings.trim(text);
  }
`;

export function facade(members: string): string {
  return `package shop;\n\nfinal class Facade {\n${members}}\n`;
}

export function run(files: Readonly<Record<string, string>>, rule = RULE, accepted?: RegExp) {
  const project = recipeProject({ files, rule, ...(accepted === undefined ? {} : { accepted }) });
  const notes = project.result.notes.map((note) => note.replace(/^.*?: left as is, /u, ''));
  return { ...project, notes };
}
