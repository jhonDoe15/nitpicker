import { decodeEntities } from '../../../../../../../shared/ingest/report-records.mts';
import { textOf } from '../../../../../../../shared/values/readers.mts';

export type StrictElement = {
  readonly name: string;
  readonly attrs: ReadonlyMap<string, string>;
  readonly children: StrictElement[];
  text: string;
};
type Reading = { readonly root: StrictElement; readonly open: StrictElement[] };

const SPACE = String.raw`[ \t\r\n]`;
const NAME = String.raw`[A-Za-z_][\w:.-]{0,99}`;
const ENTITY = '&(?:lt|gt|amp|quot|apos);';
const VALUE = `"(?:[^<&"]|${ENTITY})*"|'(?:[^<&']|${ENTITY})*'`;
const EQUALS = `${SPACE}*=${SPACE}*`;
const DECLARATION = new RegExp(
  [
    String.raw`^<\?xml${SPACE}+version${EQUALS}(?:"1\.0"|'1\.0')`,
    `(?:${SPACE}+encoding${EQUALS}(?:"(?:UTF|utf)-8"|'(?:UTF|utf)-8'))?`,
    String.raw`(?:${SPACE}+standalone${EQUALS}(?:"(?:yes|no)"|'(?:yes|no)'))?${SPACE}*\?>`,
  ].join(''),
  'u',
);
const TOKEN = new RegExp(
  [
    '(?<comment><!--(?:(?!--)[^])*-->)',
    String.raw`<!\[CDATA\[(?<data>(?:(?!\]\]>)[^])*)\]\]>`,
    `</(?<closed>${NAME})${SPACE}*>`,
    `<(?<opened>${NAME})(?<attributes>(?:${SPACE}+${NAME}${EQUALS}(?:${VALUE}))*)${SPACE}*(?<empty>/?)>`,
    `(?<entity>${ENTITY})`,
    '(?<plain>[^<&]+)',
  ].join('|'),
  'guy',
);
const ATTRIBUTE = new RegExp(`(?<name>${NAME})${EQUALS}(?<value>${VALUE})`, 'gu');
const ALLOWED_TEXT =
  /^[\t\n\r\u{20}-\u{D7FF}\u{E000}-\u{FEFE}\u{FF00}-\u{FFFD}\u{10000}-\u{10FFFF}]*$/u;
const ONLY_SPACE = new RegExp(`^${SPACE}*$`, 'u');
const CDATA_END = ']]>';
const MOST_ATTRIBUTES = 50;
const DEEPEST_ELEMENT = 20;
const LONGEST_TEXT = 100_000;

function elementNamed(name: string, attrs: ReadonlyMap<string, string>): StrictElement {
  return { name, attrs, children: [], text: '' };
}

function attributesOf(source: string): ReadonlyMap<string, string> | undefined {
  const found = [...source.matchAll(ATTRIBUTE)].map(
    ({ groups }) =>
      [textOf(groups?.['name']), decodeEntities(textOf(groups?.['value']).slice(1, -1))] as const,
  );
  const attributes = new Map(found);
  return attributes.size === found.length && found.length <= MOST_ATTRIBUTES
    ? attributes
    : undefined;
}

function opens(
  open: StrictElement[],
  groups: Readonly<Record<string, string | undefined>>,
): boolean {
  const attributes = attributesOf(textOf(groups['attributes']));
  const parent = open.at(-1);
  if (attributes === undefined || parent === undefined || open.length > DEEPEST_ELEMENT) {
    return false;
  }
  const element = elementNamed(textOf(groups['opened']), attributes);
  parent.children.push(element);
  if (groups['empty'] === '') {
    open.push(element);
  }
  return true;
}

function addsText(open: readonly StrictElement[], text: string, isData: boolean): boolean {
  const parent = open.at(-1);
  if (parent === undefined || (open.length === 1 && (isData || !ONLY_SPACE.test(text)))) {
    return false;
  }
  parent.text += text;
  return true;
}

function addsContent(
  open: readonly StrictElement[],
  groups: Readonly<Record<string, string | undefined>>,
): boolean {
  const { data, entity, plain = '' } = groups;
  return data === undefined
    ? !plain.includes(CDATA_END) && addsText(open, decodeEntities(entity ?? plain), false)
    : addsText(open, data, true);
}

function takes({ open }: Reading, { groups = {} }: RegExpExecArray): boolean {
  if (groups['comment'] !== undefined) {
    return true;
  }
  if (groups['opened'] !== undefined) {
    return opens(open, groups);
  }
  if (groups['closed'] !== undefined) {
    return open.length > 1 && open.pop()?.name === groups['closed'];
  }
  return addsContent(open, groups);
}

/**
 * The root element of a text that every XML parser accepts, or undefined when that is not certain: a
 * document type, a byte order mark, a processing instruction, a character reference and an encoding
 * other than UTF-8 all leave it open.
 */
export function strictXml(source: string): StrictElement | undefined {
  const text = source.replace(DECLARATION, '');
  if (source.length > LONGEST_TEXT || !ALLOWED_TEXT.test(text)) {
    return undefined;
  }
  const root = elementNamed('', new Map());
  const reading: Reading = { root, open: [root] };
  let end = 0;
  for (const token of text.matchAll(TOKEN)) {
    if (!takes(reading, token)) {
      return undefined;
    }
    end = token.index + token[0].length;
  }
  return end === text.length && reading.open.length === 1 && root.children.length === 1
    ? root.children[0]
    : undefined;
}
