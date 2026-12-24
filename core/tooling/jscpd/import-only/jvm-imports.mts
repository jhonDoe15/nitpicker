import { textOf } from '../../../../shared/values/readers.mts';

const COMMENTS = /\/\*[\s\S]*?\*\/|\/\/[^\n]*/g;
const COMMENT_TAIL = /^\s*(?:\*\/|\*(?:[ \t][^\n]*)?\n(?:\s*\*(?!\/)[^\n]*\n)*\s*\*\/)/;
const UNCLOSED_COMMENT = /\/\*(?![\s\S]*\*\/)[\s\S]*$/;
const NAME = /^[\w.$*`]+$/;
const NAME_TAIL = /^[\w.$*`\s]*$/;
const TRAILING_SEMICOLON = /;$/;
const MODIFIERS = String.raw`(?:(?:public|private|protected|internal|abstract|final|open|sealed|non-sealed|data|enum|annotation|static|inline|value|override|suspend|const|lateinit|tailrec|external|default|synchronized|strictfp)\s+)*`;
export const JVM_OVERSHOOT = new RegExp(
  String.raw`^\s*(?:@|/[*/]|${MODIFIERS}(?:class|interface|enum|record|object|fun|typealias|val|var)\b)`,
);
const DECLARATION = /^\s*(?:import|package)\s/m;

function withoutSemicolon(line: string): string {
  return line.trimEnd().replace(TRAILING_SEMICOLON, '');
}

function isDeclarationLine(line: string): boolean {
  const body = withoutSemicolon(line).trim();
  if (body === '') {
    return line.trim() === '';
  }
  const [keyword, ...names] = body.split(/\s+/);
  return (
    (keyword === 'import' || keyword === 'package') &&
    names.length > 0 &&
    names.every((name) => NAME.test(name))
  );
}

export function jvmImportsOnly(fragment: string): boolean {
  const text = fragment
    .replace(COMMENT_TAIL, '')
    .replace(COMMENTS, '')
    .replace(UNCLOSED_COMMENT, '');
  if (text.trim() === '') {
    return true;
  }
  const [first, ...rest] = text.split('\n');
  return (
    DECLARATION.test(text) &&
    NAME_TAIL.test(withoutSemicolon(textOf(first))) &&
    rest.every(isDeclarationLine)
  );
}
