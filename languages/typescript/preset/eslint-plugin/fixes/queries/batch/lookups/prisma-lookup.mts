import type { TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { typeServices } from '../../../../rules/security/security-values.mts';
import { isReference } from '../../../../rules/typed/typescript-views.mts';
import type { OrmCall } from '../../orm/orm-call.mts';
import { packageVersion } from '../../../../../dependency-versions/library-behaviour.mts';
import { isAtLeast } from '../../orm/project-files.mts';
import { isTypeScriptFile, printedType } from '../text.mts';
import {
  keyedWhere,
  optionsAllowed,
  resolvedLookup,
  selectIncludes,
  soleObjectArgument,
  valueOf,
  type Lookup,
  type Site,
} from './lookup-plan.mts';

const ROW_METHODS = new Set(['findUnique', 'findFirst']);
const WHERE = 'where';
const SELECT = 'select';
const NO_MIDDLEWARE_MAJOR = 6;
const ROW_OPTIONS = new Set([WHERE, SELECT, 'include']);
const LIST_OPTIONS = new Set([WHERE, SELECT, 'include', 'orderBy']);
export const EXTENSIONS = /\$extends|\$use\b/u;

export function hasNoMiddleware(orm: OrmCall): boolean {
  const version = orm.version ?? packageVersion(orm.declarationFile, 'prisma');
  return isAtLeast(version, NO_MIDDLEWARE_MAJOR, 0);
}

function elementOf(
  checker: TypeScript.TypeChecker,
  type: TypeScript.Type,
): TypeScript.Type | undefined {
  const [element] = [type]
    .filter(isReference)
    .filter((reference) => checker.isArrayType(reference))
    .flatMap((reference) => checker.getTypeArguments(reference).slice(0, 1));
  return element;
}

function valueTypeOf(site: Site, kind: Lookup['kind']): string | undefined {
  const services = typeServices(site.context);
  if (services === undefined || !isTypeScriptFile(site.context.filename)) {
    return undefined;
  }
  const checker = services.program.getTypeChecker();
  const awaited = checker.getAwaitedType(services.getTypeAtLocation(site.call));
  const type =
    awaited && (kind === 'row' ? checker.getNonNullableType(awaited) : elementOf(checker, awaited));
  const text = type && printedType(checker, type, services.esTreeNodeToTSNodeMap.get(site.call));
  return text && (kind === 'row' ? text : `Array<${text}>`);
}

function fitsOptions(
  site: Site,
  argument: TSESTree.ObjectExpression,
  { kind, keyName }: { readonly kind: Lookup['kind']; readonly keyName: string | undefined },
): boolean {
  return (
    keyName !== undefined &&
    optionsAllowed(site, argument, kind === 'row' ? ROW_OPTIONS : LIST_OPTIONS) &&
    selectIncludes(valueOf(argument, SELECT), keyName)
  );
}

export function prismaLookup(site: Site): Lookup | undefined {
  const { call, orm, context } = site;
  const kind = ROW_METHODS.has(orm.method) ? 'row' : 'list';
  const found = soleObjectArgument(call);
  if (
    (kind === 'list' && orm.method !== 'findMany') ||
    found === undefined ||
    !hasNoMiddleware(orm) ||
    EXTENSIONS.test(context.sourceCode.text)
  ) {
    return undefined;
  }
  const { argument, callee } = found;
  const keyed = keyedWhere(site, valueOf(argument, WHERE));
  return resolvedLookup(site, {
    callee,
    keyed,
    kind,
    rename: 'findMany',
    optionsFit: fitsOptions(site, argument, { kind, keyName: keyed?.keyName }),
    keyText: (name, part) => `${name}: { in: ${part} }`,
    valueTypeOf,
  });
}
