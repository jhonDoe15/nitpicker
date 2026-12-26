import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { GRADLE_DIRECTORY } from '../../../catalog/java-build.mts';
import { escapeXml } from '../../../../../shared/xml/xml-write.mts';
import { type ProxyAnnotations, projectProxyAnnotations } from './proxy-annotations.mts';
import { schedulesConcurrently } from '../scheduling/concurrent-schedules.mts';
import { textOf } from '../../../../../shared/values/readers.mts';

export const SPRING_RULESET = path.join(GRADLE_DIRECTORY, 'spring-ruleset.xml');
const PROXY_RULES = ['SpringProxyMethodVisibility', 'SpringProxySelfCall'];
const SCHEDULE_RULE = 'SpringScheduledFixedDelay';
const RULESET_FILE = 'spring-ruleset-project.xml';
const RULE_END = '  </rule>';

function escaped(text: string): string {
  return textOf(escapeXml(text));
}

function property(name: string, values: readonly string[]): string {
  return `      <property name="${name}" value="${escaped(values.join(','))}"/>`;
}

export function springRuleset(
  { proxied, constraints }: ProxyAnnotations,
  { concurrentSchedules }: { readonly concurrentSchedules: boolean },
): string {
  const reference = escaped(SPRING_RULESET);
  const replaced = concurrentSchedules ? [...PROXY_RULES, SCHEDULE_RULE] : PROXY_RULES;
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<ruleset name="nitpicker-spring" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">',
    "  <description>Nitpicker's Spring rules, told what it found in the project.</description>",
    `  <rule ref="${reference}">`,
    ...replaced.map((rule) => `    <exclude name="${rule}"/>`),
    RULE_END,
    ...PROXY_RULES.flatMap((rule) => [
      `  <rule ref="${reference}/${rule}">`,
      '    <properties>',
      property('projectProxyAnnotations', proxied),
      property('projectConstraintAnnotations', constraints),
      '    </properties>',
      RULE_END,
    ]),
    ...(concurrentSchedules
      ? [
          `  <rule ref="${reference}/${SCHEDULE_RULE}">`,
          '    <properties>',
          property('projectConcurrentSchedules', ['true']),
          '    </properties>',
          RULE_END,
        ]
      : []),
    '</ruleset>',
    '',
  ].join('\n');
}

export function writeSpringRuleset(projectRoot: string, directory: string): string | undefined {
  const annotations = projectProxyAnnotations(projectRoot);
  const concurrent = schedulesConcurrently(projectRoot);
  if (annotations.proxied.length === 0 && annotations.constraints.length === 0 && !concurrent) {
    return undefined;
  }
  const file = path.join(directory, RULESET_FILE);
  writeFileSync(file, springRuleset(annotations, { concurrentSchedules: concurrent }));
  return file;
}
