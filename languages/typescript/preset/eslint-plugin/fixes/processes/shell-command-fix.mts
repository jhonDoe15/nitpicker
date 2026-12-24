import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type SourceCode } from '../../rules/typed/node-views.mts';
import { hasCommentIn, type ReportFix } from '../support/ranges.mts';
import { isPlainObject, keyName, removingProperty } from '../support/objects.mts';

type Part =
  | { readonly text: string; readonly expression?: undefined }
  | { readonly text?: undefined; readonly expression: TSESTree.Expression };
type Word = Part[];
type CalleeRename = { readonly range: TSESTree.Range; readonly text: string };

const FILE_FORMS = new Map([
  ['exec', 'execFile'],
  ['execSync', 'execFileSync'],
]);
const SHELL_SYNTAX = /[|&;<>()$`\\"'*?[\]{}~#!\n\r]/u;
const CHILD_PROCESS = new Set(['child_process', 'node:child_process']);

function quoted(text: string): string {
  return `'${text.replaceAll('\\', '\\\\').replaceAll("'", "\\'")}'`;
}

function templateText(text: string): string {
  return text.replaceAll('\\', '\\\\').replaceAll('`', '\\`').replaceAll('${', '\\${');
}

function argumentSource(sourceCode: SourceCode, parts: readonly Part[]): string {
  const only = parts.length === 1 ? parts[0] : undefined;
  if (only?.text !== undefined) {
    return quoted(only.text);
  }
  if (only !== undefined) {
    const isLiteral =
      only.expression.type === AST_NODE_TYPES.Literal ||
      only.expression.type === AST_NODE_TYPES.TemplateLiteral;
    return isLiteral
      ? sourceCode.getText(only.expression)
      : `String(${sourceCode.getText(only.expression)})`;
  }
  const body = parts.map((part) =>
    part.text === undefined
      ? `\${${sourceCode.getText(part.expression)}}`
      : templateText(part.text),
  );
  return `\`${body.join('')}\``;
}

function pushPieces(words: Word[], text: string): void {
  for (const piece of text.split(/(\s+)/u)) {
    if (/^\s+$/u.test(piece)) {
      words.push([]);
    } else if (piece !== '') {
      words.at(-1)?.push({ text: piece });
    }
  }
}

function wordsOf(template: TSESTree.TemplateLiteral): Word[] {
  const words: Word[] = [[]];
  for (const [index, quasi] of template.quasis.entries()) {
    pushPieces(words, String(quasi.value.cooked));
    const expression = template.expressions[index];
    if (expression !== undefined) {
      words.at(-1)?.push({ expression });
    }
  }
  return words.filter((word) => word.length > 0);
}

function isCleanText(words: readonly Word[]): boolean {
  const [program = []] = words;
  const isStatic = program.every((part) => part.text !== undefined && !part.text.includes('='));
  return (
    isStatic &&
    words.every((word) =>
      word.every((part) => part.text === undefined || !SHELL_SYNTAX.test(part.text)),
    )
  );
}

function localName(sourceCode: SourceCode, imported: string): string | undefined {
  const specifiers = sourceCode.ast.body.flatMap((node) =>
    node.type === AST_NODE_TYPES.ImportDeclaration && CHILD_PROCESS.has(node.source.value)
      ? node.specifiers
      : [],
  );
  return specifiers.find(
    (specifier) =>
      specifier.type === AST_NODE_TYPES.ImportSpecifier && nameOf(specifier.imported) === imported,
  )?.local.name;
}

function renamedCallee(
  sourceCode: SourceCode,
  callee: TSESTree.Node,
  { name, target }: { readonly name: string; readonly target: string },
): CalleeRename | undefined {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    const local = localName(sourceCode, target);
    const isImported = localName(sourceCode, name) === callee.name;
    return local === undefined || !isImported ? undefined : { range: callee.range, text: local };
  }
  return callee.type === AST_NODE_TYPES.MemberExpression && !callee.computed
    ? { range: callee.property.range, text: target }
    : undefined;
}

function acceptsRest(call: TSESTree.CallExpression): boolean {
  return call.arguments.slice(1).every((argument) => {
    const isFunction = argument.type.includes('Function');
    const isOptions =
      isPlainObject(argument) && !argument.properties.some((p) => keyName(p) === 'shell');
    return isFunction || isOptions;
  });
}

function cleanWords(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  template: TSESTree.TemplateLiteral,
): Word[] | undefined {
  const words = wordsOf(template);
  return words.length > 0 && isCleanText(words) && !hasCommentIn(sourceCode, call.range)
    ? words
    : undefined;
}

export function execFileFix(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  name: string,
): ReportFix | undefined {
  const template = call.arguments[0];
  const target = FILE_FORMS.get(name);
  if (
    template?.type !== AST_NODE_TYPES.TemplateLiteral ||
    target === undefined ||
    !acceptsRest(call)
  ) {
    return undefined;
  }
  const words = cleanWords(sourceCode, call, template);
  const callee = renamedCallee(sourceCode, call.callee, { name, target });
  if (words === undefined || callee === undefined) {
    return undefined;
  }
  const [program = [], ...rest] = words;
  const list = rest.map((word) => argumentSource(sourceCode, word)).join(', ');
  const replacement = `${argumentSource(sourceCode, program)}, [${list}]`;
  return (fixer) => [
    fixer.replaceTextRange(callee.range, callee.text),
    fixer.replaceTextRange(template.range, replacement),
  ];
}

type LiteralCommand = { readonly range: TSESTree.Range; readonly words: readonly string[] };

function literalCommand(command: TSESTree.Node | undefined): LiteralCommand | undefined {
  if (command?.type !== AST_NODE_TYPES.Literal) {
    return undefined;
  }
  const { value: text, range } = command;
  if (typeof text !== 'string' || SHELL_SYNTAX.test(text) || text.trim() === '') {
    return undefined;
  }
  return { range, words: text.trim().split(/\s+/u) };
}

function shellProperty(options: TSESTree.Node | undefined): TSESTree.Property | undefined {
  if (options?.type !== AST_NODE_TYPES.ObjectExpression) {
    return undefined;
  }
  return options.properties.find(
    (property): property is TSESTree.Property =>
      property.type === AST_NODE_TYPES.Property && keyName(property) === 'shell',
  );
}

function shellRemoval(
  sourceCode: SourceCode,
  options: TSESTree.Node | undefined,
): ReturnType<typeof removingProperty> | undefined {
  const shell = shellProperty(options);
  const isShellTrue = shell?.value.type === AST_NODE_TYPES.Literal && shell.value.value === true;
  return isShellTrue ? removingProperty(sourceCode, shell) : undefined;
}

function isPlainList(list: TSESTree.Node | undefined): boolean {
  return (
    list?.type !== AST_NODE_TYPES.ArrayExpression ||
    list.elements.every(
      (element) => element !== null && element.type !== AST_NODE_TYPES.SpreadElement,
    )
  );
}

function keepsProgram(words: readonly string[], list: TSESTree.Node | undefined): boolean {
  const hasList = list?.type === AST_NODE_TYPES.ArrayExpression;
  return (
    isPlainList(list) &&
    !words.slice(0, 1).some((program) => program.includes('=')) &&
    (!hasList || words.length === 1)
  );
}

export function dropShellFix(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): ReportFix | undefined {
  const [command, second, third] = call.arguments;
  const literal = literalCommand(command);
  const hasList = second?.type === AST_NODE_TYPES.ArrayExpression;
  const options = hasList ? third : second;
  const removal = shellRemoval(sourceCode, options);
  if (
    removal === undefined ||
    !isPlainObject(options) ||
    literal === undefined ||
    !keepsProgram(literal.words, second)
  ) {
    return undefined;
  }
  if (literal.words.length === 1) {
    return removal;
  }
  const program = literal.words.slice(0, 1).map(quoted).join('');
  const list = literal.words.slice(1).map(quoted).join(', ');
  return (fixer) => [
    fixer.replaceTextRange(literal.range, `${program}, [${list}]`),
    ...[removal(fixer)].flat(),
  ];
}
