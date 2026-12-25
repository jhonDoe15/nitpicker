import { describe, expect, it } from 'vitest';
import { resolveHeadPolicy } from '../../../../shared/head-policy.mts';
import { acceptedBy } from '../../../../shared/project-rules/families/rule-choices.mts';
import { mergeLayers } from '../../layers/merge.mts';
import { validateConfig } from '../../validate.mts';

const RULE = 'failed-read-as-empty';

function accepting(accept: unknown): { rules: Record<string, unknown> } {
  return { rules: { [RULE]: { accept } } };
}

describe('rules config', () => {
  it.each([
    [{ rules: {} }],
    [{ preset: 'java', rules: {} }],
    [accepting([])],
    [accepting(['log'])],
    [accepting(['report', 'log'])],
    [{ preset: 'javascript', ...accepting(['report']) }],
  ])('accepts %j', (config) => {
    expect(validateConfig(config)).toEqual(config);
  });

  it.each([
    [{ rules: [] }, /"rules" must be an object of settings by rule id/],
    [{ rules: { [RULE]: true } }, /"rules.failed-read-as-empty" must be an object such as/],
    [{ rules: { [RULE]: { allow: [] } } }, /unknown key "allow" in "rules.failed-read-as-empty"/],
    [{ rules: { [RULE]: {} } }, /"rules.failed-read-as-empty.accept" must be an array of/],
    [accepting('log'), /must be an array of: log, report/],
    [accepting(['logs']), /unknown value "logs" in "rules.failed-read-as-empty.accept"/],
    [accepting([null]), /unknown value "null"/],
    [accepting(['log', 'log']), /must not contain duplicates/],
    [{ rules: { 'failed-read-as-emty': {} } }, /which has no settings.*failed-read-as-empty/],
    [{ preset: 'java', ...accepting(['log']) }, /No rule of the java preset has settings/],
  ])('rejects %j', (config, message) => {
    expect(() => validateConfig(config)).toThrow(message);
  });

  it('is part of the policy that the analyzers read', () => {
    expect(resolveHeadPolicy(accepting(['log'])).rules).toEqual({ [RULE]: { accept: ['log'] } });
  });

  it('merges a shared config rule by rule', () => {
    expect(mergeLayers([accepting(['log']), { rules: {} }])).toEqual(accepting(['log']));
  });

  it('lets a project go back to the default of a shared config', () => {
    const merged = mergeLayers([accepting(['log']), accepting([])]);

    expect(validateConfig(merged)).toEqual(accepting([]));
    expect(acceptedBy(resolveHeadPolicy(merged).rules, RULE)).toEqual([]);
  });
});
