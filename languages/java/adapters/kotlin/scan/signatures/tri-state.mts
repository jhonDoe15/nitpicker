import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { TRI_STATE_BOOLEAN } from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import { parenDepths, splitArguments } from '../kotlin-source.mts';
import {
  enclosingOpens,
  hasModifier,
  isAlwaysBound,
  isMappedClass,
  isMappedMember,
  isMappedText,
  isMemberLevel,
  memberText,
  typeHeaderAt,
} from './declarations.mts';
import type { Scanned, Subjected } from '../typed/scan-shapes.mts';

const HEADER = new RegExp(
  [
    String.raw`(?<![\w.])(?:(fun)\s+(?:<[^>]*>\s*)?(?:[\w.<>?]+\.)?([A-Za-z_]\w*)`,
    String.raw`|(class)\s+([A-Za-z_]\w*)(?:\s*<[^>]*>)?(?:\s+(?:private|internal|protected|public))?(?:\s+constructor)?`,
    String.raw`|(constructor))\s*\(`,
  ].join(''),
  'g',
);
const TRI_STATE_PARAMETER = /^\s*(?:(?:val|var)\s+)?([A-Za-z_]\w*)\s*:\s*Boolean\?\s*(?:=|$)/;
const OVERRIDE_PARAMETER = /\boverride\b/;
const NULLABLE_BOOLEAN = 'Boolean?';
const RETURN_TYPE = /^\s*:\s*Boolean\?(?![\w?])/;
const PROPERTY = /(?<![\w.])(?:val|var)\s+([A-Za-z_]\w*)\s*:\s*(Boolean\?)(?![\w?])/g;

const TRI_STATE_MESSAGES = {
  [TRI_STATE_BOOLEAN]:
    'Use an `enum class` that names each state (`Mode.ON`, `Mode.OFF`, `Mode.AUTO`): a `Boolean?` is true, false or null, so this has three states that the type does not name. A plain `Boolean` is fine only when it is not a flag that switches the function between two behaviors.',
};

function triStateParameter(text: string): string | undefined {
  return OVERRIDE_PARAMETER.test(text) || isMappedText(text)
    ? undefined
    : TRI_STATE_PARAMETER.exec(text)?.[1];
}

function partFindings(
  code: string,
  part: { readonly start: number; readonly end: number },
  { name, owner }: { readonly name: string; readonly owner: number | undefined },
): Subjected[] {
  const text = code.slice(part.start, part.end);
  const parameter = triStateParameter(text);
  if (parameter === undefined || (owner !== undefined && isAlwaysBound(code, owner, text))) {
    return [];
  }
  return [
    {
      rule: TRI_STATE_BOOLEAN,
      offset: part.start + text.indexOf(parameter),
      subject: `${name}(${parameter})`,
    },
  ];
}

function parameterFindings(code: string, header: RegExpExecArray, open: number): Subjected[] {
  const { parts, close } = splitArguments(code, open);
  const name = present(header[2] ?? header[4] ?? header[5]);
  const mapped = header[3] === 'class' && isMappedClass(code, header.index);
  const owner = header[3] === 'class' ? header.index : undefined;
  const parameters = mapped
    ? []
    : parts.flatMap((part) => partFindings(code, part, { name, owner }));
  return header[1] === 'fun' ? [...parameters, ...returnFindings(code, close, name)] : parameters;
}

function returnFindings(code: string, close: number, name: string): Subjected[] {
  const returned = RETURN_TYPE.exec(code.slice(close + 1));
  return returned === null
    ? []
    : [
        {
          rule: TRI_STATE_BOOLEAN,
          offset: close + 1 + returned[0].lastIndexOf(NULLABLE_BOOLEAN),
          subject: `${name}()`,
        },
      ];
}

function isMappedProperty(code: string, enclosing: Int32Array, index: number): boolean {
  const owner = typeHeaderAt(code, present(enclosing[index]));
  const bound = owner !== undefined && isAlwaysBound(code, owner, memberText(code, index));
  return (
    bound || isMappedMember(code, index) || (owner !== undefined && isMappedClass(code, owner))
  );
}

function propertyFindings(code: string): Subjected[] {
  const enclosing = enclosingOpens(code);
  const depths = parenDepths(code);
  return [...code.matchAll(PROPERTY)]
    .filter(
      ({ index }) =>
        depths[index] === 0 &&
        !hasModifier(code, index, 'override') &&
        isMemberLevel(code, enclosing, index) &&
        !isMappedProperty(code, enclosing, index),
    )
    .map((match) => ({
      rule: TRI_STATE_BOOLEAN,
      offset: match.index + match[0].lastIndexOf(present(match[2])),
      subject: present(match[1]),
    }));
}

export function triStateBooleans(scanned: Scanned): Subjected[] {
  const { code } = scanned;
  const signatures = [...code.matchAll(HEADER)]
    .filter((header) => header[1] !== 'fun' || !hasModifier(code, header.index, 'override'))
    .flatMap((header) => parameterFindings(code, header, header.index + header[0].length - 1));
  return [...signatures, ...propertyFindings(code)];
}

export const kotlinSourceRules = { messages: TRI_STATE_MESSAGES, main: [triStateBooleans] };
