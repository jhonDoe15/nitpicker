import type { Member, OutlineType } from '../../../source/frames/java-members.mts';
import { handsOff, type LambdaBody } from './deferred-code.mts';
import {
  annotationsOf,
  bodyStart,
  memberHeader,
  typeHeader,
  type Names,
} from './java-type-names.mts';

type PluginFile = {
  readonly clean: string;
  readonly names: Names;
  readonly types: readonly OutlineType[];
  readonly lambdas: readonly LambdaBody[];
};

const PLAY_PLUGIN = 'play.PlayPlugin';
const START_METHODS = new Set(['onApplicationStart', 'afterApplicationStart']);
const INERT = new Set(['Override', 'SuppressWarnings', 'Deprecated']);
const EXTENDS = /\bextends\s+([\w$.]+)/u;
const NO_PARAMETERS = /\(\s*\)/u;
const TYPE_ARGUMENTS = /<(?:[^<>]|<[^<>]*>)*>/gu;

function extendsPlayPlugin(header: string, names: Names): boolean {
  const parent = EXTENDS.exec(header.replaceAll(TYPE_ARGUMENTS, ''))?.[1];
  if (parent === undefined || /\bimplements\b/u.test(header)) {
    return false;
  }
  const qualified = names.imports.get(parent) ?? parent;
  return qualified === PLAY_PLUGIN || (parent === 'PlayPlugin' && names.wildcards.includes('play'));
}

export function isPluginStartShape(facts: PluginFile, type: OutlineType, member: Member): boolean {
  const header = typeHeader(facts.clean, type);
  const written = memberHeader(facts.clean, member);
  return (
    type.kind === 'class' &&
    START_METHODS.has(String(member.name)) &&
    NO_PARAMETERS.test(written) &&
    extendsPlayPlugin(header, facts.names) &&
    [...annotationsOf(header, facts.names), ...annotationsOf(written, facts.names)].every(
      (annotation) => INERT.has(annotation.simple),
    ) &&
    !handsOff(facts, { start: bodyStart(facts.clean, member), end: Number(member.end) })
  );
}
