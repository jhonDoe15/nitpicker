import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-unhandled-request-passthrough.mts';

const tester = typescriptRuleTester();

const project = mkdtempSync(path.join(tmpdir(), 'mock-servers-'));
mkdirSync(path.join(project, 'mocks'));
writeFileSync(
  path.join(project, 'mocks', 'server.ts'),
  "import * as path from 'node:path';\nimport { setupServer } from 'msw/node';\nexport const server = setupServer();\n",
);
writeFileSync(path.join(project, 'mocks', 'app.ts'), 'export const server = createApp();\n');
writeFileSync(
  path.join(project, 'mocks', 'strict.ts'),
  "import { setupServer } from 'msw/node';\nexport const server = setupServer();\nserver.events.on('request:unhandled', fail);\n",
);
writeFileSync(
  path.join(project, 'mocks', 'listed.ts'),
  "import { setupServer } from 'msw/node';\nconst server = setupServer();\nexport { server };\n",
);
writeFileSync(
  path.join(project, 'mocks', 'unlisted.ts'),
  "import { setupServer } from 'msw/node';\nconst server = setupServer();\nexport * from './server';\nexport { other as server };\n",
);
writeFileSync(
  path.join(project, 'mocks', 'forwarded.ts'),
  "import { setupServer } from 'msw/node';\nconst server = setupServer();\nexport { server } from './app';\n",
);
const filename = path.join(project, 'setup.test.ts');
const local = "import { setupServer } from 'msw/node'; const server = setupServer(); ";
const shared = "import { server } from './mocks/server'; ";
const flagged = (code: string) => ({
  code,
  filename,
  errors: [{ messageId: 'passthrough' as const }],
});

tester.run('no-unhandled-request-passthrough', rule, {
  valid: [
    `${local}server.listen({ onUnhandledRequest: 'error' });`,
    `${local}server.listen({ onUnhandledRequest(request, print) { print.error(); } });`,
    `${local}server.listen({ onUnhandledRequest: strategy });`,
    `${local}server.listen(options);`,
    `${local}server.listen({ ...options });`,
    `${local}server.events.on('request:unhandled', fail); server.listen();`,
    "import { setupWorker } from 'msw/browser'; const worker = setupWorker(); worker.listen();",
    'const server = createServer(); server.listen();',
    'app.listen(0);',
    `${local}server.use(http.all('*', () => HttpResponse.error())); server.listen();`,
    `import request from 'supertest'; ${local}server.listen({ onUnhandledRequest: 'bypass' });`,
    { code: "import { server } from './mocks/strict'; server.listen();", filename },
    { code: "import { server } from './mocks/app'; server.listen();", filename },
    { code: "import { server } from 'some-package'; server.listen();", filename },
    { code: "import { server } from './mocks/unlisted'; server.listen();", filename },
    { code: "import { server } from './mocks/forwarded'; server.listen();", filename },
    { code: "import server from './mocks/server'; server.listen();", filename },
    `${local}server.listen({ 'onUnhandledRequest': 'error' });`,
  ],
  invalid: [
    flagged(`${local}beforeAll(() => server.listen());`),
    flagged(`${local}server.listen({});`),
    flagged(`${local}server.listen({ onUnhandledRequest: 'bypass' });`),
    flagged(`${local}server.listen({ onUnhandledRequest: 'warn' });`),
    flagged(`${local}server.listen({ 'onUnhandledRequest': 'warn' });`),
    flagged(`${local}server.listen({ quiet: true });`),
    flagged("import { server } from './mocks/listed'; server.listen();"),
    flagged(`${shared}beforeAll(() => server.listen());`),
    flagged("import { server } from './mocks/server.js'; server.listen();"),
    flagged("import { setupServer as serve } from 'msw/node'; const api = serve(); api.listen();"),
  ],
});
