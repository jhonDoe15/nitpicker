import type { Member, OutlineType } from '../../../source/frames/java-members.mts';
import { handsOff, type LambdaBody } from './deferred-code.mts';
import {
  annotationsOf,
  bodyStart,
  memberHeader,
  typeHeader,
  type Annotation,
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
const PLAY_JOB = 'play.jobs.Job';
const ON_START = 'play.jobs.OnApplicationStart';
const JOB_METHODS = new Set(['doJob', 'doJobWithResult']);
const OWN_JOB = String.raw`(?:(?:(?:[\w$]+\s*\.\s*)?this|super)\s*\.\s*)?`;
const SCHEDULING = String.raw`(?<![\w$.]|\bnew\s)${OWN_JOB}(?:in|now|every|afterRequest)\s*\(`;
const HANDS_ITSELF = String.raw`(?<![\w$])this(?![\w$])(?!\s*\.)`;
const RUNS_AGAIN = new RegExp(`${SCHEDULING}|${HANDS_ITSELF}`, 'u');
const SYNCHRONOUS = /^(?:\(\s*(?:async\s*=\s*false\s*)?\))?$/u;
const INERT = new Set(['Override', 'SuppressWarnings', 'Deprecated']);
const EXTENDS = /\bextends\s+([\w$.]+)/u;
const NO_PARAMETERS = /\(\s*\)/u;
const TYPE_ARGUMENTS = /<(?:[^<>]|<[^<>]*>)*>/gu;

function extendsPlayType(header: string, names: Names, expected: string): boolean {
  const parent = EXTENDS.exec(header.replaceAll(TYPE_ARGUMENTS, ''))?.[1];
  if (parent === undefined || /\bimplements\b/u.test(header)) {
    return false;
  }
  const qualified = names.imports.get(parent) ?? parent;
  const pkg = expected.slice(0, expected.lastIndexOf('.'));
  const simple = expected.slice(pkg.length + 1);
  return qualified === expected || (parent === simple && names.wildcards.includes(pkg));
}

function runsBeforeRequests(annotation: Annotation): boolean {
  return annotation.qualified.includes(ON_START) && SYNCHRONOUS.test(annotation.args);
}

function areInert(annotations: readonly Annotation[]): boolean {
  return annotations.every((annotation) => INERT.has(annotation.simple));
}

function runsOnceAtStart(onType: readonly Annotation[]): boolean {
  return (
    onType.some(runsBeforeRequests) &&
    areInert(onType.filter((annotation) => !runsBeforeRequests(annotation)))
  );
}

export function isPluginStartShape(facts: PluginFile, type: OutlineType, member: Member): boolean {
  const header = typeHeader(facts.clean, type);
  const written = memberHeader(facts.clean, member);
  return (
    type.kind === 'class' &&
    START_METHODS.has(String(member.name)) &&
    NO_PARAMETERS.test(written) &&
    extendsPlayType(header, facts.names, PLAY_PLUGIN) &&
    areInert([...annotationsOf(header, facts.names), ...annotationsOf(written, facts.names)]) &&
    !handsOff(facts, { start: bodyStart(facts.clean, member), end: Number(member.end) })
  );
}

export function isStartJobShape(facts: PluginFile, type: OutlineType, member: Member): boolean {
  const header = typeHeader(facts.clean, type);
  const written = memberHeader(facts.clean, member);
  return (
    type.kind === 'class' &&
    JOB_METHODS.has(String(member.name)) &&
    NO_PARAMETERS.test(written) &&
    extendsPlayType(header, facts.names, PLAY_JOB) &&
    runsOnceAtStart(annotationsOf(header, facts.names)) &&
    !RUNS_AGAIN.test(facts.clean.slice(type.start, type.end)) &&
    areInert(annotationsOf(written, facts.names)) &&
    !handsOff(facts, { start: bodyStart(facts.clean, member), end: Number(member.end) })
  );
}
