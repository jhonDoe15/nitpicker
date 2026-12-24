import { BLOCK_COMMENT } from '../../../../../../../shared/patterns/text-patterns.mts';
const HEX_BODY = '(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3,4})';
const HEX = `#${HEX_BODY}(?![\\w-])`;
const CASELESS_HEX = '#(?:[\\da-f]{8}|[\\da-f]{6}|[\\da-f]{3,4})';
const HEX_START = '(?<![\\w&#/-])';
const NOT_A_SELECTOR = '(?![^;}]*\\{)';
const FUNCTION_NAMES = '(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)';
const COLOR_SPACES = 'srgb|display-p3|a98-rgb|prophoto-rgb|rec2020|xyz(?:-d50|-d65)?';
const FUNCTION_FORMS = `${FUNCTION_NAMES}\\(\\s*[\\d.+-][^)\\]]*\\)|color\\(\\s*(?:${COLOR_SPACES})\\b[^)\\]]*\\)`;
const FUNCTION_CALL = `(?:${FUNCTION_FORMS})`;
const COLOR_PROPERTY =
  '(?:--[\\w-]+|(?:background|border(?:-(?:top|right|bottom|left|block|inline)(?:-(?:start|end))?)?|outline|column-rule|text-decoration|text-emphasis)(?:-color|-image)?|color|fill|stroke|stop-color|flood-color|lighting-color|caret-color|accent-color|scrollbar-color|box-shadow|text-shadow|filter|mask-image)';

const longHex = /^#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/u;
const shortHex = /^#[0-9a-fA-F]{3,4}$/u;
const wholeFunction = new RegExp(`^${FUNCTION_CALL}$`, 'iu');
const functionCall = new RegExp(`(?<![\\w-])(${FUNCTION_FORMS})`, 'iu');
const anyHex = new RegExp(`${HEX_START}(${HEX})`, 'u');
const cssHex = new RegExp(`${HEX_START}(${HEX})${NOT_A_SELECTOR}`, 'u');
const arbitraryValue = new RegExp(
  `(?<!\\w)[\\w:/-]*-\\[(${CASELESS_HEX}|${FUNCTION_FORMS})\\]`,
  'iu',
);
const NAMED_COLOR_PROPERTY =
  '(?:color|background(?:-color)?|border-color|fill|stroke|outline-color|text-decoration-color|caret-color)';

const cssDeclaration = new RegExp(`(?:^|[;{\\s])${COLOR_PROPERTY}\\s*:([^;{}]*)`, 'gu');
const plainDeclaration = new RegExp(`(?:^|[;{])\\s*${COLOR_PROPERTY}\\s*:([^;{}]*)`, 'gu');
const namedColorDeclaration = new RegExp(
  `(?:^|[;{\\s])${NAMED_COLOR_PROPERTY}\\s*:\\s*([a-zA-Z]+)\\s*(?:!important\\s*)?(?=[;}]|$)`,
  'gu',
);
const urlReference = /url\([^)]*\)/giu;

const NAMED_COLORS = new Set(
  `aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue blueviolet brown
  burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan darkblue darkcyan
  darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta darkolivegreen darkorange darkorchid
  darkred darksalmon darkseagreen darkslateblue darkslategray darkslategrey darkturquoise darkviolet
  deeppink deepskyblue dimgray dimgrey dodgerblue firebrick floralwhite forestgreen fuchsia gainsboro
  ghostwhite gold goldenrod gray green greenyellow grey honeydew hotpink indianred indigo ivory khaki
  lavender lavenderblush lawngreen lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow
  lightgray lightgreen lightgrey lightpink lightsalmon lightseagreen lightskyblue lightslategray
  lightslategrey lightsteelblue lightyellow lime limegreen linen magenta maroon mediumaquamarine
  mediumblue mediumorchid mediumpurple mediumseagreen mediumslateblue mediumspringgreen mediumturquoise
  mediumvioletred midnightblue mintcream mistyrose moccasin navajowhite navy oldlace olive olivedrab
  orange orangered orchid palegoldenrod palegreen paleturquoise palevioletred papayawhip peachpuff peru
  pink plum powderblue purple rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown
  seagreen seashell sienna silver skyblue slateblue slategray slategrey snow springgreen steelblue tan
  teal thistle tomato turquoise violet wheat white whitesmoke yellow yellowgreen`.split(/\s+/u),
);

export type ColorContext = {
  readonly whole: boolean;
  readonly css: boolean;
  readonly style: boolean;
  readonly colorPosition: boolean;
};

function colorIn(text: string, hexPattern: RegExp): string | undefined {
  return (hexPattern.exec(text) ?? functionCall.exec(text))?.[1];
}

function declaredColor(text: string, declaration: RegExp): string | undefined {
  for (const match of text.matchAll(declaration)) {
    const color = colorIn(String(match[1]), anyHex);
    if (color !== undefined) {
      return color;
    }
  }
  return undefined;
}

function declaredNamedColor(text: string): string | undefined {
  for (const match of text.matchAll(namedColorDeclaration)) {
    const color = namedColor(String(match[1]));
    if (color !== undefined) {
      return color;
    }
  }
  return undefined;
}

function wholeColor(text: string, looseContext: boolean): string | undefined {
  if (longHex.test(text) || wholeFunction.test(text)) {
    return text;
  }
  return looseContext && shortHex.test(text) ? text : undefined;
}

export function findColor(
  rawText: string,
  { whole, css, style, colorPosition }: ColorContext,
): string | undefined {
  const withoutUrls = rawText.replaceAll(urlReference, '');
  const text = css ? withoutUrls.replaceAll(BLOCK_COMMENT, '') : withoutUrls;
  const looseContext = css || style || colorPosition;
  const wholeMatch = whole ? wholeColor(text.trim(), looseContext) : undefined;
  return wholeMatch ?? innerColor(text, css, looseContext);
}

function innerColor(text: string, css: boolean, looseContext: boolean): string | undefined {
  const embedded = looseContext ? colorIn(text, css ? cssHex : anyHex) : undefined;
  const found = embedded ?? arbitraryValue.exec(text)?.[1];
  return found ?? declarationColor(text, css);
}

function declarationColor(text: string, css: boolean): string | undefined {
  const declared = declaredColor(text, css ? cssDeclaration : plainDeclaration);
  return declared ?? (css ? declaredNamedColor(text) : undefined);
}

export function namedColor(text: string): string | undefined {
  const name = text.trim().toLowerCase();
  return NAMED_COLORS.has(name) ? name : undefined;
}
