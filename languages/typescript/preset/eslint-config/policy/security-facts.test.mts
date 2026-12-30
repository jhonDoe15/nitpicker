import { describe, expect, it } from 'vitest';
import { tempProjects } from '../test-support/temp-projects.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { lintFixture } from '../../failure-messages/test-support/harness.mts';
import { defaultResolvedLayout } from '../../layout.mts';
import { type PolicyProject, policyPart } from '../../test-support/policy-part.mts';
import { securityFactsFor } from './security-facts.mts';

const projectWith = tempProjects('nitpicker-security-facts-');

const manifest = (dependencies: Readonly<Record<string, string>>) => ({
  'package.json': { dependencies },
});

const policyOf = async (project: PolicyProject = {}) => policyPart(['production-policy'], project);
const defaultPolicy = await policyOf();

async function optionsOf(rule: string, project: PolicyProject) {
  const settings = (await policyOf(project)).map(({ rules }) => rules?.[rule]);
  return listOf(settings.find((setting) => setting !== undefined))[1];
}

function securityRuleIds(filename: string, code: string, config = defaultPolicy) {
  return lintFixture({ config, filename, code })
    .map((message) => message.ruleId)
    .filter((ruleId) => /tls|timeout|sql|hash|deserialization/u.test(ruleId ?? ''));
}

function secretRuleIds(filename: string, code: string) {
  return lintFixture({ config: defaultPolicy, filename, code })
    .map((message) => message.ruleId)
    .filter((ruleId) => /secret/u.test(ruleId ?? ''));
}

describe('security facts', () => {
  it.each(['vue', 'svelte', 'preact', 'solid-js', '@angular/core', 'react'])(
    'checks fetch only in the server code of a %s project',
    async (name) => {
      const project = { manifest: { dependencies: { [name]: '1.0.0' } } };

      expect(fieldOf(await optionsOf('nitpicker/require-http-timeout', project), 'fetch')).toBe(
        'server-code',
      );
    },
  );

  it('checks fetch in a server project', async () => {
    const server = await policyOf({ manifest: { dependencies: { express: '4.0.0' } } });

    expect(
      securityRuleIds('src/x.ts', 'export const get = (u: string) => fetch(u);', server),
    ).toEqual(['nitpicker/require-http-timeout']);
  });

  it('reads the installed js-yaml and node-fetch majors', async () => {
    const root = projectWith({
      ...manifest({ 'js-yaml': '^4.1.0', 'node-fetch': '^3.0.0' }),
      'node_modules/js-yaml/package.json': { version: '3.14.1' },
    });

    const { yamlMajor, nodeFetchTimeout } = await securityFactsFor(root, defaultResolvedLayout);

    expect({ yamlMajor, nodeFetchTimeout }).toEqual({ yamlMajor: 3, nodeFetchTimeout: false });
  });

  it('accepts the node-fetch 2 timeout option', async () => {
    const facts = await securityFactsFor(
      projectWith(manifest({ 'node-fetch': '^2.6.7' })),
      defaultResolvedLayout,
    );

    expect(facts.nodeFetchTimeout).toBe(true);
  });

  it('finds a timeout set once for the whole project in a production module', async () => {
    const root = projectWith({
      ...manifest({ axios: '1.0.0', undici: '6.0.0' }),
      'src/http-defaults.ts': 'import axios from "axios";\naxios.defaults.timeout = 10_000;\n',
      'src/dispatcher.ts':
        'import { Agent, setGlobalDispatcher } from "undici";\nsetGlobalDispatcher(new Agent({ headersTimeout: 10_000, bodyTimeout: 10_000 }));\n',
    });

    expect((await securityFactsFor(root, defaultResolvedLayout)).httpDefaults).toEqual([
      'axios',
      'fetch',
    ]);
  });

  it('finds the default of an axios instance loaded with require', async () => {
    const root = projectWith({
      ...manifest({ axios: '1.0.0' }),
      'src/http.js': "const http = require('axios');\nhttp.defaults.timeout = 5_000;\n",
    });

    expect((await securityFactsFor(root, defaultResolvedLayout)).httpDefaults).toEqual(['axios']);
  });

  it('passes the SQL library and the YAML major to their rules', async () => {
    const project = { manifest: { dependencies: { postgres: '3.4.0', 'js-yaml': '^3.14.1' } } };

    expect([
      await optionsOf('nitpicker/no-sql-string-building', project),
      await optionsOf('nitpicker/no-unsafe-deserialization', project),
    ]).toEqual([{ sqlLibrary: 'postgres' }, { yamlMajor: 3 }]);
  });

  it('looks in every source root, whatever its name, and nowhere else', async () => {
    const text = 'import axios from "axios";\naxios.defaults.timeout = 5;\n';
    const root = projectWith({ ...manifest({}), 'app/[lang]/deep/http.ts': text });
    const facts = await Promise.all(
      [['app/[lang]'], ['.'], ['app/l', 'src']].map((sourceRoots) =>
        securityFactsFor(root, { sourceRoots, isSourceFile: () => true }),
      ),
    );

    expect(facts.map(({ httpDefaults }) => httpDefaults)).toEqual([['axios'], ['axios'], []]);
  });

  it('ignores a zero timeout, other objects and test files', async () => {
    const root = projectWith({
      ...manifest({ axios: '1.0.0' }),
      'src/zero.ts': 'import axios from "axios";\naxios.defaults.timeout = 0;\n',
      'src/other.ts': 'import axios from "axios";\nsettings.defaults.timeout = 5;\n',
      'src/setup.test.ts': 'import axios from "axios";\naxios.defaults.timeout = 5;\n',
    });

    expect((await securityFactsFor(root, defaultResolvedLayout)).httpDefaults).toEqual([]);
  });
});

describe('security rule scope', () => {
  const code =
    'import https from "node:https";\nexport const insecureAgent = new https.Agent({ rejectUnauthorized: false });\nexport const ping = (u: string) => fetch(u);\n';

  it.each([
    'src/test-support/tls-server.ts',
    'src/mocks/handlers.ts',
    'src/__fixtures__/agent.ts',
    'src/__mocks__/agent.ts',
    'src/components/Button.stories.ts',
    'src/setupTests.ts',
  ])('does not apply to the test support file %s', (file) => {
    expect(securityRuleIds(file, code)).toEqual([]);
  });

  it('applies to production code', () => {
    expect(securityRuleIds('src/feature/agent.ts', code)).toEqual([
      'nitpicker/no-disabled-tls-verification',
      'nitpicker/require-http-timeout',
    ]);
  });
});

describe('secret rule scope', () => {
  const code =
    'export const url = "postgres://app:Hunter2x@db/app";\nexport const log = (token: string) => console.log(token);\n';

  it.each([
    'src/test-support/credentials.ts',
    'src/mocks/handlers.ts',
    'src/__fixtures__/credentials.ts',
    'src/components/Button.stories.ts',
  ])('does not apply to the test support file %s', (file) => {
    expect(secretRuleIds(file, code)).toEqual([]);
  });

  it('applies to production code', () => {
    expect(secretRuleIds('src/feature/credentials.ts', code)).toEqual([
      'nitpicker/no-hardcoded-secret',
      'nitpicker/no-secret-in-log',
    ]);
  });
});
