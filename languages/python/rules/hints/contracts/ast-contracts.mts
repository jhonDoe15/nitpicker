import {
  CONTRACT_INFRASTRUCTURE_TYPE,
  HANDLER_ENTITY_TYPE,
} from '../../../catalog/rules/ids/code-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

function contractParts(subject: string) {
  const [member = '', kind = 'persistence', type = '<type>'] = subject.split('|');
  return { member, kind, type };
}

function describeContract(subject: string): string {
  const { member, kind, type } = contractParts(subject);
  return kind === 'persistence'
    ? `Take a repository or a port (a \`Protocol\` the feature defines) and return frozen dataclasses or domain types from \`${member}\`: \`${type}\` is a persistence handle, so every importer of this feature depends on its database session`
    : `Take plain values and return a frozen dataclass or a domain type from \`${member}\`, and read the request in the route handler or view: \`${type}\` is a web request or response object, so every importer of this feature needs a live HTTP exchange`;
}

function handlerParts(subject: string) {
  const [handler = '', site = 'return type', entity = '<Entity>', orm = 'ORM'] = subject.split('|');
  return { handler, site, entity, orm };
}

function siteText(site: string) {
  return site.endsWith('=') ? `\`${site}\`` : site.replace(/^parameter (.+)$/u, 'parameter `$1`');
}

function describeHandler(subject: string): string {
  const { handler, site, entity, orm } = handlerParts(subject);
  return `Take and return a separate schema (a Pydantic model or a frozen dataclass) in the ${siteText(site)} of route handler \`${handler}\` and map \`${entity}\` to it in the service: \`${entity}\` is a ${orm} entity, so the response serializes every column and loaded relation and ties the API to the database schema`;
}

export const CONTRACT_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [CONTRACT_INFRASTRUCTURE_TYPE],
    describe: describeContract,
    allowed:
      'Keep a persistence handle inside a repository class, a module named for infrastructure (`adapters.py`, `persistence.py`, `repository.py`, `db.py`, `deps.py`) or a module whose name starts with `_`, and pass it in from the composition root; read a request in the route handler or view and pass the values in.',
  },
  {
    tool: RULES_TOOL,
    rules: [HANDLER_ENTITY_TYPE],
    describe: describeHandler,
    allowed:
      'A SQLModel class without `table=True` or a django-ninja `Schema` is a schema, not an entity.',
  },
];
