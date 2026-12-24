import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { PROXIED } from '../../kotlin/review-rules/spring/spring-types.mts';
import { CONSTRAINT_NAMES } from '../../kotlin/review-rules/validation/constraint-names.mts';
import { byText } from '../../../../../shared/text-order/by-text.mts';
import { SPRING_RULESET, springRuleset, writeSpringRuleset } from './proxy-ruleset.mts';

const ruleset = readFileSync(SPRING_RULESET, 'utf8');
const proxiedNames: Iterable<string> = PROXIED;
const constraintNames: Readonly<Record<string, readonly string[]>> = CONSTRAINT_NAMES;
const roots: string[] = [];

function xpathOf(rule: string): string {
  const start = ruleset.indexOf(`<rule name="${rule}"`);
  return ruleset.slice(start, ruleset.indexOf('</rule>', start));
}

function quoted(text: string): string[] {
  return [...text.matchAll(/'([\w.$]+)'/gu)].map((match) => String(match[1]));
}

function listOf(xpath: string, from: string, to: string): string[] {
  return quoted(xpath.slice(xpath.indexOf(from), xpath.indexOf(to, xpath.indexOf(from))));
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe.each(['SpringProxyMethodVisibility', 'SpringProxySelfCall'])('%s', (rule) => {
  const xpath = xpathOf(rule);

  it('lists the proxied annotations the Kotlin rules know', () => {
    expect(listOf(xpath, '$proxyNames :=', '$projectProxyAnnotations').sort(byText)).toEqual(
      [...proxiedNames].sort(byText),
    );
  });

  it('lists the Bean Validation and Hibernate Validator constraints', () => {
    function names(from: string, to: string): string[] {
      return listOf(xpath, from, to).filter((name) => !name.includes('.'));
    }

    expect(names('$constraintNames :=', 'return')).toEqual(
      constraintNames['jakarta.validation.constraints'],
    );
    expect(names("'javax.validation.constraints.' ||", 'return')).toEqual(
      constraintNames['org.hibernate.validator.constraints'],
    );
  });
});

describe('springRuleset', () => {
  it('passes the project annotations to both proxy rules and keeps the other Spring rules', () => {
    const text = springRuleset(
      { proxied: ['shop.Audited', 'shop.Outer$Later'], constraints: [] },
      { concurrentSchedules: false },
    );

    expect([...text.matchAll(/<rule ref="([^"]+)"/gu)].map((match) => match[1])).toEqual([
      SPRING_RULESET,
      `${SPRING_RULESET}/SpringProxyMethodVisibility`,
      `${SPRING_RULESET}/SpringProxySelfCall`,
    ]);
    expect(text.match(/<exclude name="(\w+)"\/>/gu)).toEqual([
      '<exclude name="SpringProxyMethodVisibility"/>',
      '<exclude name="SpringProxySelfCall"/>',
    ]);
    expect(text.match(/<property name="\w+" value="[^"]*"\/>/gu)).toEqual([
      '<property name="projectProxyAnnotations" value="shop.Audited,shop.Outer$Later"/>',
      '<property name="projectConstraintAnnotations" value=""/>',
      '<property name="projectProxyAnnotations" value="shop.Audited,shop.Outer$Later"/>',
      '<property name="projectConstraintAnnotations" value=""/>',
    ]);
  });

  it('writes nothing for a project without annotations of its own, so the shipped rule set applies', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'proxy-ruleset-'));
    roots.push(root);

    expect(writeSpringRuleset(root, root)).toBeUndefined();
  });
});

describe('springRuleset for a project whose scheduler runs tasks concurrently', () => {
  function rulesetFor(files: Readonly<Record<string, string>>): string | undefined {
    const root = mkdtempSync(path.join(tmpdir(), 'proxy-ruleset-'));
    roots.push(root);
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), text);
    }
    const written = writeSpringRuleset(root, root);
    return written === undefined ? undefined : readFileSync(written, 'utf8');
  }

  it.each([
    ['src/main/resources/application.yml', 'spring.threads.virtual.enabled: true\n'],
    ['app/src/main/resources/application-prod.properties', 'spring.threads.virtual.enabled=true\n'],
    ['src/main/java/shop/Jobs.java', 'class Jobs { Object s = new SimpleAsyncTaskScheduler(); }\n'],
  ])('tells the fixed rate rule about %s', (name, text) => {
    expect(rulesetFor({ [name]: text })).toBe(
      springRuleset({ proxied: [], constraints: [] }, { concurrentSchedules: true }),
    );
  });

  it.each([
    ['src/main/resources/application.properties', 'spring.threads.virtual.enabled=false\n'],
    ['src/test/resources/application.properties', 'spring.threads.virtual.enabled=true\n'],
    ['src/main/java/shop/Jobs.java', 'class Jobs { ThreadPoolTaskScheduler s; }\n'],
  ])('leaves a pooled scheduler alone: %s', (name, text) => {
    expect(rulesetFor({ [name]: text })).toBeUndefined();
  });
});

describe('the scheduler scan', () => {
  it.each([
    [
      'src/main/resources/application.yml',
      'spring.threads.virtual.enabled: ${VIRTUAL:true}\n',
      true,
    ],
    ['src/main/java/shop/Jobs.java', '// no SimpleAsyncTaskScheduler here\nclass Jobs {}\n', false],
  ])('reads %s', (name, text, concurrent) => {
    const root = mkdtempSync(path.join(tmpdir(), 'proxy-ruleset-'));
    roots.push(root);
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);

    expect(writeSpringRuleset(root, root) !== undefined).toBe(concurrent);
  });
});
