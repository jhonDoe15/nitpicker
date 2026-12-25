import { firstGroups } from '../../../../../../shared/lists/match-pairs.mts';
import type { ProjectText } from '../../project-texts.mts';
import { namesIn } from '../named-anywhere.mts';
import { HEADER } from './outer-names.mts';

const LISTED = String.raw`get(?:Declared)?Classes|get(?:PermittedSubclasses|NestMembers)`;
const LISTS_NESTED = new RegExp(
  String.raw`\.\s*(?:${LISTED})\s*\(\s*\)|::\s*(?:${LISTED})\b|\.\s*(?:declared|nested)Classes\b`,
  'u',
);
const LOGGER =
  /\bgetLog(?:ger)?\s*\(\s*(?:[\w$.]+\s*\.\s*class|(?:this\s*\.\s*)?getClass\s*\(\s*\))\s*\)/gu;
const CLASS_LITERAL = /([\w$]+)\s*(?:\.|::)\s*class\b/gu;
const OBJECT_CLASS = new RegExp(
  [
    String.raw`(?<receiver>[\w$)\]]\s*\??\.\s*)?(?:\bgetClass\s*\(\s*\)|\bjavaClass\b)`,
    String.raw`\b(?<bound>[a-z][\w$]*)\s*::\s*class\b(?:\s*\.\s*java\b)?`,
    String.raw`(?<reference>::)\s*getClass\b`,
  ].join('|'),
  'gu',
);
const OWN = /\b(?:this|super)\s*\??\.\s*(?=(?:getClass|javaClass)\b)/gu;
const COMPARED_BEFORE = /(?:[!=]=|\+)\s*(?:[\w$.]|\(\s*\))*$/u;
const GIVES_CLASSES = String.raw`${LISTED}|(?:declared|nested)Classes|get(?:Superclass|EnclosingClass|DeclaringClass)`;
const ONLY_ASKED = new RegExp(String.raw`^\s*(?:[!=]=|\+|\??\.\s*(?!${GIVES_CLASSES}))`, 'u');
const NEARBY = 60;

type Texts = readonly ProjectText[];
type Handed = { readonly own: boolean; readonly other: boolean };

function handedOn(code: string): Handed {
  const plain = code.replaceAll(LOGGER, '').replaceAll(OWN, '');
  const found = [...plain.matchAll(OBJECT_CLASS)].filter(
    ({ 0: whole, index }) =>
      !(
        ONLY_ASKED.test(plain.slice(index + whole.length, index + whole.length + NEARBY)) ||
        COMPARED_BEFORE.test(plain.slice(Math.max(0, index - NEARBY), index))
      ),
  );
  const isOther = found.map(({ groups }) =>
    [groups?.['receiver'], groups?.['bound'], groups?.['reference']].some(
      (part) => part !== undefined && part !== 'this',
    ),
  );
  return { own: isOther.includes(false), other: isOther.includes(true) };
}

export function reachedByReflection(
  texts: Texts,
  heirsOf: (name: string) => ReadonlySet<string>,
): (heirs: ReadonlySet<string>) => boolean {
  const codes = texts.flatMap(({ code }) => code ?? []);
  const callers = codes.filter((code) => LISTS_NESTED.test(code));
  if (callers.length === 0) {
    return () => false;
  }
  const listing = new Set(callers.flatMap((code) => firstGroups(code, HEADER)));
  const handing = codes.map((code) => ({ code, handed: handedOn(code) }));
  const isAnyListed = handing.some(
    ({ code, handed }) => handed.other && namesIn(code).some((name) => listing.has(name)),
  );
  if (isAnyListed) {
    return () => true;
  }
  const names = new Set([
    ...callers.flatMap(namesIn),
    ...codes.flatMap((code) => firstGroups(code.replaceAll(LOGGER, ''), CLASS_LITERAL)),
    ...handing
      .filter(({ handed }) => handed.own)
      .flatMap(({ code }) => firstGroups(code, HEADER))
      .flatMap((name) => [...heirsOf(name)]),
  ]);
  return (heirs) => [...heirs].some((name) => names.has(name));
}
