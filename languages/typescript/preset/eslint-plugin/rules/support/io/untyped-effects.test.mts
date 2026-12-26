import { LOOP_RULE, looped, naming } from './test-support/loop-effects.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';

const HOISTED = /^(import [^;]+;) (.+)$/u;

function run(code: string): string {
  const [, header = '', body = code] = HOISTED.exec(code) ?? [];
  return `${header} export async function run(ids) { ${looped(body)} }`;
}

function reports(code: string, path: string) {
  return { code: run(code), errors: naming(path) };
}

typescriptRuleTester().runWithoutFixes(`${LOOP_RULE}: io effects without types`, {
  valid: [
    'import http from "http"; http.createServer(handler);',
    'import dns from "node:dns"; dns.setServers(list);',
    'import { Kafka } from "kafkajs"; Kafka.connect();',
    'String(value).replace("a", "b");',
    'label.render();',
  ].map(run),
  invalid: [
    reports('import dns from "node:dns"; dns.resolveTxt(host);', '`dns.resolveTxt()`'),
    reports('import dns from "dns"; dns.lookup(host);', '`dns.lookup()`'),
    reports('db!.users.findAll();', '`db.users.findAll()`'),
    reports('(await connect()).db.query(text);', '`connect().db.query()`'),
    reports('dbs["main"].repo.save(row);', '`dbs.[].repo.save()`'),
    reports('repo.save([, row]);', '`repo.save()`'),
    reports('api.send(new PingCommand());', '`api.send()`'),
    reports('redis.clients[0].send(command);', '`redis.clients.[].send()`'),
    reports('(await db.loader)().replace("a", "b");', '`db.loader().replace()`'),
    reports('db["pick"]().replace("a", "b");', '`db.[]().replace()`'),
  ],
});
