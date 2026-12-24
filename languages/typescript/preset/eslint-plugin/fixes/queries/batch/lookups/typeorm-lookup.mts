import type { TSESTree } from '@typescript-eslint/utils';
import { typeServices } from '../../../../rules/security/security-values.mts';
import { isModernTypeorm } from '../../orm/project-files.mts';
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

const FIND_BY = 'findBy';
const BY_FORMS = new Map([
  ['findOneBy', FIND_BY],
  [FIND_BY, FIND_BY],
]);
const OPTION_FORMS = new Map([
  ['findOne', 'find'],
  ['find', 'find'],
]);
const ROW_METHODS = new Set(['findOneBy', 'findOne']);
const OPTIONS = new Set([
  'where',
  'select',
  'relations',
  'order',
  'withDeleted',
  'loadEagerRelations',
]);

function valueTypeOf(site: Site, kind: Lookup['kind']): string | undefined {
  const services = typeServices(site.context);
  const { entity } = site.orm;
  if (services === undefined || entity === undefined || !isTypeScriptFile(site.context.filename)) {
    return undefined;
  }
  const text = printedType(
    services.program.getTypeChecker(),
    entity,
    services.esTreeNodeToTSNodeMap.get(site.call),
  );
  return text === undefined || kind === 'row' ? text : `${text}[]`;
}

function findOptionsFit(
  site: Site,
  argument: TSESTree.ObjectExpression,
  keyName: string | undefined,
): boolean {
  if (BY_FORMS.has(site.orm.method)) {
    return true;
  }
  return (
    optionsAllowed(site, argument, OPTIONS) &&
    selectIncludes(valueOf(argument, 'select'), String(keyName))
  );
}

function kindOf(method: string): Lookup['kind'] {
  return ROW_METHODS.has(method) ? 'row' : 'list';
}

export function typeormLookup(site: Site): Lookup | undefined {
  const { call, orm } = site;
  const rename = BY_FORMS.get(orm.method) ?? OPTION_FORMS.get(orm.method);
  const found = soleObjectArgument(call);
  if (
    rename === undefined ||
    orm.entity === undefined ||
    !isModernTypeorm(orm.version) ||
    found === undefined
  ) {
    return undefined;
  }
  const { argument, callee } = found;
  const where = BY_FORMS.has(orm.method) ? argument : valueOf(argument, 'where');
  const keyed = keyedWhere(site, where);
  return resolvedLookup(site, {
    callee,
    keyed,
    rename,
    kind: kindOf(orm.method),
    optionsFit: findOptionsFit(site, argument, keyed?.keyName),
    keyText: (name, part) => `${name}: In(${part})`,
    valueTypeOf,
  });
}
