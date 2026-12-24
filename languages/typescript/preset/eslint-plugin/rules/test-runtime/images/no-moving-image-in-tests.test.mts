import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-moving-image-in-tests.mts';

const imports =
  "import { GenericContainer } from 'testcontainers';\n" +
  "import { PostgreSqlContainer } from '@testcontainers/postgresql';\n";

function valid(body: string) {
  return { code: imports + body };
}

function invalid(body: string, count = 1) {
  return {
    code: imports + body,
    errors: Array.from({ length: count }, () => ({ messageId: 'moving' as const })),
  };
}

typescriptRuleTester().run('no-moving-image-in-tests', rule, {
  valid: [
    valid("new GenericContainer('redis:7.4');"),
    valid("new GenericContainer('orders-service:latest');"),
    valid("new GenericContainer('ghcr.io/acme/orders');"),
    valid("new PostgreSqlContainer('postgres:17.2');"),
    valid("new GenericContainer('redis@sha256:00');"),
    valid("new GenericContainer('localhost/app');"),
    valid("new GenericContainer('registry:5000/app:1.2');"),
    valid("new GenericContainer('5.4.3');"),
    valid('new GenericContainer(process.env.IMAGE);'),
    valid("class Plain { constructor() { super('redis'); } }"),
    valid("super('redis');"),
    valid("let image = 'redis';\nimage = 'redis:7';\nnew GenericContainer(image);"),
    valid('const version = 7;\nnew GenericContainer(`redis:${version}`);'),
    valid('new PostgreSqlContainer();'),
    { code: "import { GenericContainer } from './fakes';\nnew GenericContainer('redis');" },
    { code: "import { Network } from 'testcontainers';\nnew Network('redis');" },
    valid(
      "await GenericContainer.fromDockerfile('.').build('app:latest');\nnew GenericContainer('app:latest');",
    ),
    valid("vi.mock('testcontainers');\nnew GenericContainer('redis');"),
    valid("new GenericContainer('cafe0123beef');"),
  ],
  invalid: [
    invalid("new GenericContainer('redis' as const);"),
    invalid("const BASE = 'redis' as string;\nconst IMAGE = BASE;\nnew GenericContainer(IMAGE!);"),
    invalid("new GenericContainer('redis');"),
    invalid("new GenericContainer('docker.io/library/redis:latest');"),
    invalid("new PostgreSqlContainer('postgres:latest');"),
    invalid('new GenericContainer(`nginx`);'),
    invalid("const IMAGE = 'redis:latest';\nnew GenericContainer(IMAGE);"),
    invalid(
      "class Cache extends GenericContainer {\n  constructor() {\n    super('redis');\n  }\n}",
    ),
  ],
});
