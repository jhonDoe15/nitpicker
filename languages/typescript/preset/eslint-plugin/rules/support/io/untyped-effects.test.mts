import { effects, effectsProbe } from '../../../test-support/projects/effects-probe.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';

typescriptRuleTester().run('io effects without types', effectsProbe, {
  valid: [
    'import http from "http"; http.createServer(handler);',
    'import dns from "node:dns"; dns.setServers(list);',
    'import { Kafka } from "kafkajs"; Kafka.connect();',
    'String(value).replace("a", "b");',
    'label.render();',
  ],
  invalid: [
    effects('import dns from "node:dns"; dns.resolveTxt(host);', ['remote', '`dns.resolveTxt()`']),
    effects('import dns from "dns"; dns.lookup(host);', ['remote', '`dns.lookup()`']),
    effects('db!.users.findAll();', ['database', '`db.users.findAll()`']),
    effects('(await connect()).db.query(text);', ['database', '`connect().db.query()`']),
    effects('dbs["main"].repo.save(row);', ['database,write', '`dbs.[].repo.save()`']),
    effects('repo.save([, row]);', ['database,write', '`repo.save()`']),
    effects('api.send(new PingCommand());', ['remote', '`api.send()`']),
    effects('redis.clients[0].send(command);', ['database,cache', '`redis.clients.[].send()`']),
    effects('(await db.loader)().replace("a", "b");', [
      'database,write',
      '`db.loader().replace()`',
    ]),
    effects('db["pick"]().replace("a", "b");', ['database,write', '`db.[]().replace()`']),
  ],
});
