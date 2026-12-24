import path from 'node:path';
import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import type { CallSite } from '../transaction-types.mts';

const ANNOTATIONS = /@[\w.]+(?:\s*\((?:[^()]|\([^()]*\))*\))?/gu;
const DECLARED_NAME = /([\w$]+)\s*\(/u;
const HIDDEN_IN_KOTLIN = /\b(?:private|protected|internal)\b/u;
const PUBLIC_IN_JAVA = /\bpublic\b/u;
const OWN_RECEIVER = /\bthis\s*(?:\.\s*)?$/u;
const OTHER_RECEIVER = /(?:\.|::)\s*$/u;
const FRESH_RECEIVER = /\bnew\s+[\w.]+\s*(?:<[^()]*>\s*)?\([^()]*\)\s*\.\s*$/u;
const NOT_INTERCEPTED = /\b(?:static|final)\b/u;
const OUTSIDE_PROXY = /@(?:[\w.]*\.)?(?:PostConstruct|TransactionalEventListener)\b/u;
const LOOKBEHIND = 80;

export type ProxiedMethod = {
  readonly header: string;
  readonly file: string;
  readonly kotlin: boolean;
};

export type SelfCalls = {
  readonly sitesOf: (name: string) => readonly CallSite[];
  readonly textOf: (file: string) => string;
  readonly transactional: (site: CallSite) => boolean;
  readonly firstVisit: (method: string) => boolean;
};

function isPublic(signature: string, kotlin: boolean): boolean {
  if (kotlin) {
    return !HIDDEN_IN_KOTLIN.test(signature);
  }
  const modifiers = signature.slice(0, signature.indexOf('('));
  return PUBLIC_IN_JAVA.test(modifiers) && !NOT_INTERCEPTED.test(modifiers);
}

function textBefore(text: string, site: CallSite): string {
  return text.slice(Math.max(0, site.offset - LOOKBEHIND), site.offset);
}

function callsItself(text: string, site: CallSite): boolean {
  const before = textBefore(text, site);
  return OWN_RECEIVER.test(before) || !(site.reference || OTHER_RECEIVER.test(before));
}

function selfCalls(file: string, sites: readonly CallSite[], textOf: SelfCalls['textOf']) {
  const owner = path.basename(file).replace(/\.\w+$/u, '');
  const subclass = new RegExp(
    String.raw`(?:\bextends\s+|\)?\s*:\s*)${escapeRegExp(owner)}\b\s*[({<]`,
    'u',
  );
  return sites.filter((site) => {
    const inherits = site.file === file || subclass.test(textOf(site.file));
    return inherits && callsItself(textOf(site.file), site);
  });
}

export function reachedThroughProxy(
  { header, file, kotlin }: ProxiedMethod,
  { sitesOf, textOf, transactional, firstVisit }: SelfCalls,
): boolean {
  const signature = header.replaceAll(ANNOTATIONS, ' ');
  const name = DECLARED_NAME.exec(signature)?.[1];
  if (name === undefined || OUTSIDE_PROXY.test(header) || !isPublic(signature, kotlin)) {
    return false;
  }
  if (!firstVisit(JSON.stringify([file, name]))) {
    return true;
  }
  const sites = sitesOf(name);
  return (
    !sites.some((site) => FRESH_RECEIVER.test(textBefore(textOf(site.file), site))) &&
    selfCalls(file, sites, textOf).every((site) => transactional(site))
  );
}
