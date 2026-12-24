import { textAt } from '../../reuse/source/jvm-members.mts';
import { lineAt, openerAt, partnerAt } from '../hidden-fields/own-regions.mts';
import { declaredIn } from './declarations.mts';
import { BOXED, useForm } from './checks/forms.mts';
import { assignedLocal, inPlaceCheck, isGuard, sameCallChecked } from './checks/guards.mts';
import type { Assigned, Positions } from './checks/guards.mts';
import { resolveAt, siteAt } from './calls.mts';
import { between, splitTopLevel } from '../max-value-sums/source/source-file.mts';
import { newBefore } from './returns.mts';
import type { MethodInfo } from './model/methods.mts';
import type { FileModel, Lookup, ProjectClass, Resolved, Scope, Site, Target } from './calls.mts';
import type { Frame, SourceFile } from '../max-value-sums/sum-types.mts';

export type { FileModel, ProjectClass, Target } from './calls.mts';

export type Use = { readonly line: number; readonly form: string; readonly variable?: string };

export type SiteResult = {
  readonly target: Target;
  readonly outcome: 'use' | 'checked' | 'neutral';
  readonly use?: Use;
};

const PRIMITIVES = new Set(['int', 'long', 'short', 'byte', 'char', 'boolean', 'double', 'float']);
const NEUTRAL = 'neutral';

type FrameScope = Scope & { readonly positions: Positions };
type PassedForm = (scope: Scope, at: number) => string | undefined;

function positionsIn(source: SourceFile, frame: Frame): Positions {
  const indexes = between(frame.body.from, frame.body.to);
  return Map.groupBy(indexes, (index) => textAt(source.tokens, index));
}

type Later = {
  readonly name: string;
  readonly from: number;
  readonly to: number;
  readonly type: string;
};

function isArgument({ tokens }: SourceFile, at: number, open: number): boolean {
  return (
    ['(', ','].includes(textAt(tokens, at - 1)) &&
    [')', ','].includes(textAt(tokens, at + 1)) &&
    textAt(tokens, open) === '('
  );
}

function calledMethod(resolved: Resolved, name: string): MethodInfo | undefined {
  const methods = resolved.cls.methods.filter(
    (method) => method.name === name && method.arity === resolved.count && !method.varargs,
  );
  return methods.length === 1 ? methods[0] : undefined;
}

function parameterAt(
  scope: Scope,
  at: number,
): { cls: ProjectClass; method: MethodInfo; name: string } | undefined {
  const { source } = scope.model;
  const open = openerAt(source, at);
  const resolved = isArgument(source, at, open) ? resolveAt(scope, open - 1) : undefined;
  if (resolved === undefined) {
    return undefined;
  }
  const spans = splitTopLevel(source, { from: open + 1, to: resolved.close });
  const position = spans.findIndex((span) => at >= span.from && at < span.to);
  const method = calledMethod(resolved, textAt(source.tokens, open - 1));
  const param = method?.frame.params[position];
  return method === undefined || param === undefined
    ? undefined
    : { cls: resolved.cls, method, name: param.name };
}

function passedForm(scope: Scope, at: number): string | undefined {
  const target = parameterAt(scope, at);
  if (target === undefined) {
    return undefined;
  }
  const inside = { ...scope, model: { ...scope.model, source: target.cls.source } };
  const { from, to } = target.method.frame.body;
  const found = scanUses(inside, { name: target.name, from, to, type: '' }, undefined);
  return typeof found === 'object'
    ? `passed to \`${target.cls.name}.${target.method.name}\`, which dereferences it,`
    : undefined;
}

function outcomeAt(source: SourceFile, at: number): 'checked' | 'neutral' | undefined {
  const { tokens } = source;
  if (isGuard(source, at)) {
    return 'checked';
  }
  return textAt(tokens, at + 1) === '=' ? NEUTRAL : undefined;
}

function scanUses(
  scope: Scope,
  { name, from, to, type }: Later,
  passed: PassedForm | undefined,
): SiteResult['outcome'] | Use {
  const { source } = scope.model;
  const { tokens } = source;
  for (const at of between(from, to)) {
    if (textAt(tokens, at) !== name || textAt(tokens, at - 1) === '.') {
      continue;
    }
    const outcome = outcomeAt(source, at);
    if (outcome !== undefined) {
      return outcome;
    }
    const form = useForm(source, at, type) ?? passed?.(scope, at);
    if (form !== undefined) {
      return { line: lineAt(source, at, 0), form, variable: name };
    }
  }
  return NEUTRAL;
}

function localResult(scope: Scope, site: Site, local: Assigned): SiteResult {
  const { tokens, partner } = scope.model.source;
  const { target } = site;
  const boxed = BOXED.has(target.method.returnType) || BOXED.has(local.cast ?? '');
  const to = partnerAt(scope.model.source, local.open);
  const later = { name: local.name, from: site.close + 2, to, type: local.type };
  const found =
    PRIMITIVES.has(local.type) && boxed
      ? { line: lineAt(scope.model.source, site.name, 0), form: 'unboxed', variable: local.name }
      : scanUses(scope, later, passedForm);
  return typeof found === 'string'
    ? { target, outcome: found }
    : { target, outcome: 'use', use: found };
}

function resultOf(scope: FrameScope, site: Site): SiteResult {
  const { source } = scope.model;
  const { tokens } = source;
  const { target } = site;
  const local = assignedLocal(scope, site);
  if (inPlaceCheck(source, site) || sameCallChecked(source, scope.positions, site)) {
    return { target, outcome: 'checked' };
  }
  if (local !== undefined) {
    return localResult(scope, site, local);
  }
  const direct =
    textAt(tokens, site.close + 1) === '.' && tokens[site.close + 2]?.kind === 'identifier';
  const line = lineAt(source, site.name, 0);
  return direct
    ? { target, outcome: 'use', use: { line, form: 'dereferenced' } }
    : { target, outcome: NEUTRAL };
}

function isDeclared(model: FileModel, frame: Frame): boolean {
  const { tokens, opener, partner } = model.source;
  const open = openerAt(model.source, frame.open - 1);
  const anonymous =
    tokens[open - 1]?.text === ')' && newBefore(tokens, partnerAt(model.source, open - 1));
  return model.classes.some((cls) => cls.open === open) || anonymous;
}

export function sitesIn(model: FileModel, lookup: Lookup): SiteResult[] {
  const frames = model.source.frames.filter((frame) => isDeclared(model, frame));
  const owners = new Map<number, FrameScope>();
  for (const frame of frames) {
    const declared = declaredIn(model.source, frame);
    const scope = { model, frame, lookup, declared, positions: positionsIn(model.source, frame) };
    for (const index of between(frame.body.from, frame.body.to)) {
      owners.set(index, scope);
    }
  }
  return [...owners].flatMap(([index, scope]) => {
    const site = siteAt(scope, index);
    return site === undefined ? [] : [resultOf(scope, site)];
  });
}
