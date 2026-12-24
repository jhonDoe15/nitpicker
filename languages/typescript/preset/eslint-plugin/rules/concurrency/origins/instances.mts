import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../analysis/constant-resolution.mts';
import { memberName } from '../../security/security-values.mts';
import { annotationOf, moduleRef, typeName } from './module-refs.mts';
import type {
  ClientSpec,
  CreationNode,
  Env,
  InstanceOrigin,
  MaybeOrigin,
  Ref,
} from './origin-types.mts';

const { DefinitionType } = TSESLint.Scope;

function matchesMaker(spec: ClientSpec, name: string | undefined): boolean {
  return name !== undefined && (spec.makers.has(name) || spec.makerPattern?.test(name) === true);
}

function matchesType(spec: ClientSpec, name: string | undefined): boolean {
  return (
    name !== undefined &&
    (spec.makers.has(name) || spec.types.has(name) || spec.typePattern?.test(name) === true)
  );
}

function instance(spec: ClientSpec, ref: Ref, creation: CreationNode | undefined): InstanceOrigin {
  return { source: ref.source, spec, instance: true, creation };
}

type Imported = { readonly ref: Ref; readonly spec: ClientSpec };

function typeImport(env: Env, name: string): Imported | undefined {
  const ref = env.typeImports.get(name);
  const spec = ref === undefined ? undefined : env.clientSpec(ref.source);
  return ref === undefined || spec === undefined ? undefined : { ref, spec };
}

export function typeOrigin(
  env: Env,
  annotation: TSESTree.TSTypeAnnotation | undefined,
): MaybeOrigin {
  const type = typeName(annotation);
  const found = type === undefined ? undefined : typeImport(env, type.owner ?? type.name);
  if (type === undefined || found === undefined) {
    return undefined;
  }
  const wantedName = type.owner === undefined ? found.ref.imported : type.name;
  return matchesType(found.spec, wantedName)
    ? instance(found.spec, found.ref, undefined)
    : undefined;
}

export function parameterOrigin(env: Env, name: TSESTree.Node): MaybeOrigin {
  const parameter = name.type === AST_NODE_TYPES.AssignmentPattern ? name.left : name;
  const typed =
    name.type === AST_NODE_TYPES.Identifier || name.type === AST_NODE_TYPES.AssignmentPattern;
  return typeOrigin(env, typed ? annotationOf(parameter) : undefined);
}

function derivedBy(base: InstanceOrigin, target: TSESTree.Node): MaybeOrigin {
  return target.type === AST_NODE_TYPES.MemberExpression &&
    base.spec.derivers.has(memberName(target) ?? '')
    ? base
    : undefined;
}

type Made = { readonly ref: Ref | undefined; readonly name: string | undefined };

function madeFrom(env: Env, target: TSESTree.Node, base: Ref | undefined): Made {
  if (target.type === AST_NODE_TYPES.Identifier) {
    const ref = moduleRef(env, target, target.name);
    return { ref, name: ref?.imported };
  }
  const name = target.type === AST_NODE_TYPES.MemberExpression ? memberName(target) : undefined;
  return { ref: base, name };
}

function isMaker(spec: ClientSpec, target: TSESTree.Node, { ref, name }: Made): boolean {
  const isDefault = ref?.imported === 'default' && target.type === AST_NODE_TYPES.Identifier;
  return matchesMaker(spec, name) || (isDefault && spec.makers.has('default'));
}

export function madeBy(
  env: Env,
  site: { readonly target: TSESTree.Node; readonly call: CreationNode },
  base: MaybeOrigin,
): MaybeOrigin {
  const { target, call } = site;
  if (base?.instance === true) {
    return derivedBy(base, target);
  }
  const made = madeFrom(env, target, base);
  const spec = made.ref === undefined ? undefined : env.clientSpec(made.ref.source);
  return made.ref !== undefined && spec !== undefined && isMaker(spec, target, made)
    ? instance(spec, made.ref, call)
    : undefined;
}

function isFromAngular(env: Env, target: TSESTree.Identifier): boolean {
  const definition = findVariable(env.context, target, target.name)?.defs[0];
  return (
    definition?.type === DefinitionType.ImportBinding &&
    definition.parent.type === AST_NODE_TYPES.ImportDeclaration &&
    definition.parent.source.value === '@angular/core'
  );
}

export function injected(env: Env, call: CreationNode, target: TSESTree.Identifier): MaybeOrigin {
  const [token] = call.arguments;
  const found = token?.type === AST_NODE_TYPES.Identifier ? typeImport(env, token.name) : undefined;
  return found !== undefined &&
    isFromAngular(env, target) &&
    matchesType(found.spec, found.ref.imported)
    ? instance(found.spec, found.ref, call)
    : undefined;
}
