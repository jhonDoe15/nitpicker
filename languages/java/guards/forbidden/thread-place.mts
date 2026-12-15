import { textOf } from '../../../../shared/values/readers.mts';
import { closing } from './java-source.mts';

/**
 * Places a line of blanked Java source by brace matching: the blocks open around it, the method or
 * initializer it belongs to, and the type declaring that method. `thread-rank.mts` decides from the
 * place whether a thread start or sleep runs once or paces a worker; nothing here needs a parser.
 */
export type Block = { readonly header: string; readonly open: number };
export type Method = {
  readonly header: string;
  readonly name: string;
  readonly parameters: string;
};
export type Place = {
  readonly inner: readonly Block[];
  readonly method?: Method;
  readonly open: number;
  readonly outer: readonly Block[];
};

/** The name a static or instance initializer block gets as its method. */
export const INITIALIZER = '<init>';
export const TYPE = /\b(?:class|enum|record)\s+([\w$]+)/;
const NOT_METHODS = new Set(['if', 'for', 'while', 'switch', 'catch', 'synchronized', 'try']);

/** `name` as a literal regular expression part: Java names may hold `$`. */
export function literal(name: string): string {
  return name.replaceAll('$', String.raw`\$`);
}

/** The index of the `(` that matches the `)` ending `text`, or -1 when `text` ends otherwise. */
function opening(text: string): number {
  let depth = 0;
  for (let at = text.length - 1; at >= 0 && text.endsWith(')'); at -= 1) {
    depth += { ')': 1, '(': -1 }[text.charAt(at)] ?? 0;
    if (depth === 0) {
      return at;
    }
  }
  return -1;
}

/** Whether a block header opens a lambda or an anonymous class, whose body runs later. */
export function deferred(header: string): boolean {
  const open = opening(header);
  return (
    header.endsWith('->') || (open >= 0 && /\bnew\s+[\w.$<>?,\s]+$/.test(header.slice(0, open)))
  );
}

/** The method a block header declares; parameter lists may hold annotations with arguments. */
export function methodOf(header: string): Method | undefined {
  const signature = header.replace(/\)\s*throws\s+[\w.$,\s<>?]+$/, ')');
  const open = opening(signature);
  const head = signature.slice(0, Math.max(open, 0));
  const name = /([\w$]+)\s*$/.exec(head)?.[1] ?? '';
  const declared =
    open >= 0 && name !== '' && !NOT_METHODS.has(name) && !TYPE.test(head) && !deferred(header);
  return declared ? { header, name, parameters: signature.slice(open + 1, -1).trim() } : undefined;
}

/** The blocks open at `offset`, each with the text from the statement boundary to its brace. */
function blocksAt(text: string, offset: number): Block[] {
  const blocks: Block[] = [];
  let boundary = 0;
  let depth = 0;
  for (let at = 0; at < offset; at += 1) {
    const character = text.charAt(at);
    depth += { '(': 1, ')': -1 }[character] ?? 0;
    if (character === '{') {
      blocks.push({ header: text.slice(boundary, at).trim(), open: at });
    } else if (character === '}') {
      blocks.pop();
    }
    boundary = '{}'.includes(character) || (character === ';' && depth === 0) ? at + 1 : boundary;
  }
  return blocks;
}

/** Whether `offset` sits in the body of an expression lambda of its own statement. */
export function inExpressionLambda(text: string, offset: number): boolean {
  const before = text.slice(0, offset);
  let depth = 0;
  let inside = false;
  for (
    let at =
      Math.max(before.lastIndexOf(';'), before.lastIndexOf('{'), before.lastIndexOf('}')) + 1;
    at < offset;
    at += 1
  ) {
    inside ||= text.startsWith('->', at);
    depth = text.startsWith('->', at) ? 0 : depth + ({ '(': 1, ')': -1 }[text.charAt(at)] ?? 0);
    inside &&= depth >= 0;
  }
  return inside;
}

/** The blocks around `offset`, split at the nearest method or initializer: inside and around it. */
export function placeOf(text: string, offset: number): Place {
  const blocks = blocksAt(text, offset);
  const headers = ['', ...blocks.map(({ header }) => header)];
  const at = blocks.findLastIndex(
    ({ header }, index) =>
      methodOf(header) !== undefined ||
      (/^(?:static)?$/.test(header) && TYPE.test(textOf(headers[index]))),
  );
  const header = blocks[at]?.header ?? '';
  return {
    inner: blocks.slice(at + 1),
    open: blocks[at]?.open ?? -1,
    outer: blocks.slice(0, Math.max(at, 0)),
    ...(at < 0
      ? {}
      : { method: methodOf(header) ?? { header, name: INITIALIZER, parameters: '' } }),
  };
}

/** The header of the type that declares the method directly, or `undefined` for a nested body. */
export function ownerOf({ outer }: Place): string | undefined {
  const last = outer.at(-1)?.header ?? '';
  return TYPE.test(last) ? last : undefined;
}

/** Where the file calls `name`, qualified (`this.name(`, `Type.name(`) or not; declarations excluded. */
export function callSites(text: string, name: string): number[] {
  return [...text.matchAll(new RegExp(String.raw`(?<![\w$])${literal(name)}\s*\(`, 'g'))]
    .map((call) => call.index)
    .filter(
      (index) =>
        !/^(?:throws\b|\{)/.test(
          text.slice(closing(text, text.indexOf('(', index)) + 1).trimStart(),
        ),
    );
}

/** Whether a method reference (`this::name`, `Type::name`) hands `name` to code the file cannot see. */
export function referenced(text: string, name: string): boolean {
  return new RegExp(String.raw`::\s*${literal(name)}\b`).test(text);
}
