import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-incomplete-cache-key.mts';

const cacheKey = (names: string) => [{ messageId: 'cacheKey' as const, data: { names } }];

typescriptRuleTester().run('no-incomplete-cache-key by the form of the cache', rule, {
  valid: [
    {
      name: 'a stored item that is changed',
      code: `export class Messages {
  private readonly messages = new Map<string, Message>();
  update(feedId: string, messageId: string, data: string): Message {
    const key = \`\${feedId}:\${messageId}\`;
    const message = this.messages.get(key);
    if (message === undefined) throw new Error('not found');
    if (message.closed) return message;
    const updated = { ...message, data };
    this.messages.set(key, updated);
    return updated;
  }
}`,
    },
    {
      name: 'a cache that takes a namespace and a key',
      code: `import { packageCache } from './cache.ts';
export async function releases(source: Source, registry: string, name: string) {
  const namespace = \`releases-\${source.id}\`;
  const key = keyOf(registry, name);
  const known = await packageCache.get(namespace, key);
  if (known) return known;
  const found = await source.load(registry, name);
  await packageCache.set(namespace, key, found, 15);
  return found;
}`,
    },
    {
      name: 'collaborators of a cached object',
      code: `export class Databases {
  private readonly clients = new Map<string, Promise<Client>>();
  client(pluginId: string, connector: Connector, deps: { logger: Logger }) {
    const known = this.clients.get(pluginId);
    if (known) return known;
    const client = connector.getClient(pluginId, deps);
    this.clients.set(pluginId, client);
    return client;
  }
}`,
    },
    {
      name: 'both fields of a request',
      code: `const pages = new Map<string, string>();
export function page(request: { path: string; locale: string }) {
  const key = \`\${request.locale}:\${request.path}\`;
  const known = pages.get(key);
  if (known) return known;
  const html = render(request.path, request.locale);
  pages.set(key, html);
  return html;
}`,
    },
    {
      name: 'memoize with a key function',
      code: `import memoize from 'lodash/memoize';
export const price = memoize(
  (sku: string, currency: string) => convert(sku, currency),
  (sku, currency) => \`\${sku}:\${currency}\`,
);`,
    },
    {
      name: 'memoize that compares all arguments',
      code: `import memoize from 'memoize-one';
export const price = memoize((sku: string, currency: string) => convert(sku, currency));`,
    },
    {
      name: 'memoize with one argument',
      code: `import { memoize } from 'lodash';
export const slug = memoize((title: string) => title.toLowerCase());`,
    },
  ],
  invalid: [
    {
      name: 'a parameter as the key',
      code: `const prices = new Map<string, number>();
export function price(sku: string, currency: string) {
  const known = prices.get(sku);
  if (known !== undefined) return known;
  const found = convert(sku, currency);
  prices.set(sku, found);
  return found;
}`,
      errors: cacheKey('`currency`'),
    },
    {
      name: 'a map that is emptied when it is full',
      code: `const prices = new Map<string, number>();
export function price(shop: string, sku: string, currency: string) {
  const key = \`\${shop}:\${sku}\`;
  const known = prices.get(key);
  if (known !== undefined) return known;
  if (prices.size > 1000) prices.clear();
  const found = convert(shop, sku, currency);
  prices.set(key, found);
  return found;
}`,
      errors: cacheKey('`currency`'),
    },
    {
      name: 'one field of a request',
      code: `const pages = new Map<string, string>();
export function page(request: { path: string; locale: string }) {
  const key = \`page:\${request.path}\`;
  const known = pages.get(key);
  if (known) return known;
  const html = render(request.path, request.locale);
  pages.set(key, html);
  return html;
}`,
      errors: cacheKey('`request.locale`'),
    },
    {
      name: 'a text key in Redis',
      code: `import { redis } from './redis.ts';
export async function report(tenant: string, month: string) {
  const key = \`report:\${month}\`;
  const known = await redis.get(key);
  if (known !== null) return JSON.parse(known);
  const body = await load(tenant, month);
  await redis.set(key, JSON.stringify(body), 'EX', 3600);
  return body;
}`,
      errors: cacheKey('`tenant`'),
    },
    {
      name: 'a namespace and a key that both leave it out',
      code: `import { packageCache } from './cache.ts';
export async function releases(source: string, registry: string, name: string) {
  const key = \`\${registry}/\${name}\`;
  const known = await packageCache.get('releases', key);
  if (known) return known;
  const found = await load(source, registry, name);
  await packageCache.set('releases', key, found, 15);
  return found;
}`,
      errors: cacheKey('`source`'),
    },
    {
      name: 'memoize that only looks at the first argument',
      code: `import memoize from 'lodash/memoize';
export const price = memoize((sku: string, currency: string) => convert(sku, currency));`,
      errors: cacheKey('`currency`'),
    },
  ],
});
