export const LITERAL_OR_COMMENT =
  /"""[\s\S]*?"""|"(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|\/\*[\s\S]*?\*\/|\/\/[^\n]*/g;

export function spaces(text: string): string {
  return text.replaceAll(/[^\n]/g, ' ');
}

export function blanked(source: string): string {
  return source.replace(LITERAL_OR_COMMENT, spaces);
}
