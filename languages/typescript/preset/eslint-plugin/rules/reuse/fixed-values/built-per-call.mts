import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, isFunctionNode, referencesOf } from '../../analysis/constant-resolution.mts';
import { isStartupFunction } from '../../async/async-contexts.mts';
import { bindingsOf, type ModuleBindings } from '../../security/imported-names.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import type { FunctionNode } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { constantArguments } from '../constant-arguments.mts';
import { chainEnd } from '../../../../../../../shared/traversal.mts';
import type { Call } from '../kinds/construction-kinds.mts';
import { enclosingFunction, inCatch, runsOnce } from '../kinds/per-call.mts';
import { isFixedSchema } from './fixed-expression.mts';

export type Libraries = {
  readonly zod: ModuleBindings;
  readonly templates: ReadonlyMap<string, string>;
  readonly handlebars: ModuleBindings;
  readonly ejs: ModuleBindings;
  readonly lodash: ModuleBindings;
  readonly markdown: ModuleBindings;
};

const SCHEMAS = new Set(['object', 'strictObject', 'looseObject']);
const PARSES = new Set(['parse', 'safeParse', 'parseAsync', 'safeParseAsync', 'spa']);
const RENDERS = new Set(['render', 'renderInline', 'parse', 'parseInline']);
const SETUPS = new Set(['use', 'enable', 'disable', 'set']);

const EJS = 'ejs.compile';
const LODASH = '_.template';
const MARKDOWN = 'MarkdownIt';
const { ScopeType } = TSESLint.Scope;

const LIBRARY_FUNCTIONS: ReadonlyMap<string, string> = new Map([
  ['handlebars.compile', 'Handlebars.compile'],
  ['ejs.compile', EJS],
  ['lodash.template', LODASH],
  ['lodash-es.template', LODASH],
]);
const DEFAULT_TEMPLATES = new Set(['lodash/template', 'lodash.template', 'lodash-es/template']);

function templateImport(module: string, specifier: TSESTree.ImportClause): string | undefined {
  if (specifier.type === AST_NODE_TYPES.ImportDefaultSpecifier) {
    return DEFAULT_TEMPLATES.has(module) ? LODASH : undefined;
  }
  return specifier.type === AST_NODE_TYPES.ImportSpecifier &&
    specifier.imported.type === AST_NODE_TYPES.Identifier
    ? LIBRARY_FUNCTIONS.get(`${module}.${specifier.imported.name}`)
    : undefined;
}

function templatesIn(statement: TSESTree.ProgramStatement): [string, string][] {
  if (statement.type !== AST_NODE_TYPES.ImportDeclaration) {
    return [];
  }
  return statement.specifiers.flatMap((specifier): [string, string][] => {
    const type = templateImport(statement.source.value, specifier);
    return type === undefined ? [] : [[specifier.local.name, type]];
  });
}

function templatesOf(program: TSESTree.Program): Map<string, string> {
  return new Map(program.body.flatMap((statement) => templatesIn(statement)));
}

export function librariesOf(program: TSESTree.Program): Libraries {
  return {
    zod: bindingsOf(program, new Set(['zod', 'zod/v3', 'zod/v4'])),
    templates: templatesOf(program),
    handlebars: bindingsOf(program, new Set(['handlebars'])),
    ejs: bindingsOf(program, new Set(['ejs'])),
    lodash: bindingsOf(program, new Set(['lodash', 'lodash-es'])),
    markdown: bindingsOf(program, new Set(['markdown-it'])),
  };
}

function zodNames({ named, namespaces }: ModuleBindings): Set<string> {
  const z = [...named].filter(([, imported]) => imported === 'z').map(([local]) => local);
  return new Set([...namespaces, ...z]);
}

function ownerOf(context: Context, callee: TSESTree.Node, names: ReadonlySet<string>): boolean {
  if (callee.type !== AST_NODE_TYPES.Identifier || !names.has(callee.name)) {
    return false;
  }
  const scope = findVariable(context, callee, callee.name)?.scope.type;
  return scope === undefined || scope === ScopeType.module || scope === ScopeType.global;
}

function calledTemplate(
  context: Context,
  libraries: Libraries,
  callee: TSESTree.Identifier,
): string | undefined {
  if (ownerOf(context, callee, libraries.markdown.namespaces)) {
    return MARKDOWN;
  }
  return ownerOf(context, callee, new Set(libraries.templates.keys()))
    ? libraries.templates.get(callee.name)
    : undefined;
}

function memberTemplate(
  context: Context,
  libraries: Libraries,
  callee: TSESTree.MemberExpression,
): string | undefined {
  const method = memberName(callee);
  const known = [
    ['compile', libraries.handlebars, 'Handlebars.compile'],
    ['compile', libraries.ejs, EJS],
    ['template', libraries.lodash, LODASH],
  ] as const;
  return known.find(
    ([name, bindings]) => method === name && ownerOf(context, callee.object, bindings.namespaces),
  )?.[2];
}

function templateType(context: Context, libraries: Libraries, node: Call): string | undefined {
  const { callee } = node;
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return ownerOf(context, callee, libraries.markdown.namespaces) ? MARKDOWN : undefined;
  }
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return calledTemplate(context, libraries, callee);
  }
  return callee.type === AST_NODE_TYPES.MemberExpression
    ? memberTemplate(context, libraries, callee)
    : undefined;
}

function isSchema(context: Context, zod: ReadonlySet<string>, node: Call): boolean {
  const { callee } = node;
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    ownerOf(context, callee.object, zod) &&
    SCHEMAS.has(memberName(callee) ?? '')
  );
}

function methodCall(
  node: TSESTree.Node,
): { readonly name: string; readonly call: TSESTree.CallExpression } | undefined {
  const member = node.parent;
  if (member?.type !== AST_NODE_TYPES.MemberExpression || member.object !== node) {
    return undefined;
  }
  const call = member.parent;
  const name = memberName(member);
  return name !== undefined && call.type === AST_NODE_TYPES.CallExpression && call.callee === member
    ? { name, call }
    : undefined;
}

function chainTop(node: TSESTree.Node, stops: ReadonlySet<string>): TSESTree.Node {
  return chainEnd(node, (link) => {
    const next = methodCall(link);
    return next === undefined || stops.has(next.name) ? undefined : next.call;
  });
}

function isCalled(node: TSESTree.Node): boolean {
  return node.parent?.type === AST_NODE_TYPES.CallExpression && node.parent.callee === node;
}

function everyUse(
  context: Context,
  node: TSESTree.Node,
  allowed: (use: TSESTree.Node) => boolean,
): boolean {
  const { parent } = node;
  if (
    parent?.type !== AST_NODE_TYPES.VariableDeclarator ||
    parent.parent.kind !== 'const' ||
    parent.id.type !== AST_NODE_TYPES.Identifier
  ) {
    return false;
  }
  const uses = referencesOf(context, parent.id, parent.id.name)
    .map(({ identifier }): TSESTree.Node => identifier)
    .filter((use) => use !== parent.id && use.parent?.type !== AST_NODE_TYPES.TSTypeQuery);
  return uses.length > 0 && uses.every((use) => allowed(use));
}

function isParsed(node: TSESTree.Node): boolean {
  return PARSES.has(methodCall(node)?.name ?? '');
}

function parsedAtOnce(context: Context, top: TSESTree.Node): boolean {
  return isParsed(top) || everyUse(context, top, isParsed);
}

function fixedSetup(context: Context, node: TSESTree.Node): boolean {
  const next = methodCall(node);
  if (next === undefined) {
    return false;
  }
  if (RENDERS.has(next.name)) {
    return true;
  }
  return SETUPS.has(next.name) && constantArguments(context, next.call);
}

function setUpCall(context: Context, node: TSESTree.Node): TSESTree.CallExpression | undefined {
  const next = methodCall(node);
  return next !== undefined && SETUPS.has(next.name) && constantArguments(context, next.call)
    ? next.call
    : undefined;
}

function renderedAtOnce(context: Context, node: TSESTree.Node): boolean {
  const configured = chainEnd(node, (link) => setUpCall(context, link));
  const next = methodCall(configured);
  if (next !== undefined && SETUPS.has(next.name)) {
    return false;
  }
  return (
    RENDERS.has(next?.name ?? '') ||
    everyUse(context, configured, (use) => fixedSetup(context, use))
  );
}

function perCall(context: Context, node: TSESTree.Node): boolean {
  const fn = enclosingFunction(node);
  return (
    fn !== undefined &&
    !ancestorsOf(node)
      .filter(isFunctionNode)
      .some((host) => runsOnHostOnly(host) || runsOnMountOnly(host)) &&
    !runsOnce(fn) &&
    !inCatch(node, fn) &&
    !isStartupFunction(context, fn)
  );
}

function runsOnHostOnly(fn: FunctionNode): boolean {
  return fn.parent.type === AST_NODE_TYPES.CallExpression && runsOnce(fn);
}

const EFFECTS = new Set(['useEffect', 'useLayoutEffect']);

function runsOnMountOnly(fn: FunctionNode): boolean {
  const call = fn.parent;
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    call.callee.type !== AST_NODE_TYPES.Identifier ||
    !EFFECTS.has(call.callee.name)
  ) {
    return false;
  }
  const [effect, dependencies] = call.arguments;
  return (
    effect === fn &&
    dependencies?.type === AST_NODE_TYPES.ArrayExpression &&
    dependencies.elements.length === 0
  );
}

function schemaPerCall(context: Context, zod: ReadonlySet<string>, node: Call): string | undefined {
  const top = chainTop(node, PARSES);
  const fixed =
    parsedAtOnce(context, top) && perCall(context, node) && isFixedSchema(context, top, zod);
  return fixed ? 'z.object' : undefined;
}

function isUsedAtOnce(context: Context, type: string, node: Call): boolean {
  return type === MARKDOWN
    ? renderedAtOnce(context, node)
    : isCalled(node) || everyUse(context, node, isCalled);
}

export function builtPerCall(
  context: Context,
  libraries: Libraries,
  node: Call,
): string | undefined {
  const zod = zodNames(libraries.zod);
  if (isSchema(context, zod, node)) {
    return schemaPerCall(context, zod, node);
  }
  const type = templateType(context, libraries, node);
  if (type === undefined || !constantArguments(context, node) || !perCall(context, node)) {
    return undefined;
  }
  return isUsedAtOnce(context, type, node) ? type : undefined;
}
