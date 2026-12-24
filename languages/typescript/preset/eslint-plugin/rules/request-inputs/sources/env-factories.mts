import type TypeScript from 'typescript';
import { ts } from '../../typed/typescript-views.mts';
import { nameOf } from '../bindings/import-bindings.mts';
import { isFromPackage } from '../bindings/ts-nodes.mts';
import { castFindings, leafFindings } from '../fields/schema-fields.mts';
import type { Checker, Finding, Located } from '../problem-types.mts';

export const ENVIRONMENT = 'environment';
const ENV_FACTORIES = ['@t3-oss/env-core', '@t3-oss/env-nextjs', '@t3-oss/env-nuxt'];
const ENV_SECTIONS = new Set<string | undefined>(['server', 'client', 'shared']);

function sectionFields(section: TypeScript.ObjectLiteralElementLike, checker: Checker): Finding[] {
  if (!(ts.isPropertyAssignment(section) && ENV_SECTIONS.has(nameOf(section.name)))) {
    return [];
  }
  const fields = section.initializer;
  if (!ts.isObjectLiteralExpression(fields)) {
    return [];
  }
  return fields.properties.flatMap((field) => {
    const name = ts.isPropertyAssignment(field) ? nameOf(field.name) : undefined;
    return name === undefined || !ts.isPropertyAssignment(field)
      ? []
      : leafFindings(name, field.initializer, checker);
  });
}

export function factoryProblems(call: TypeScript.CallExpression, checker: Checker): Located[] {
  const callee = ts.isIdentifier(call.expression) ? call.expression : undefined;
  const [options] = call.arguments;
  if (!isFromPackage(callee, ENV_FACTORIES) || options === undefined) {
    return [];
  }
  const sections = ts.isObjectLiteralExpression(options) ? options.properties : [];
  const findings = sections.flatMap((section) => sectionFields(section, checker));
  return castFindings(findings, ENVIRONMENT, call);
}
