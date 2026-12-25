import path from 'node:path';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-misplaced-middleware.mts';

const EXPRESS = "import express from 'express';\nconst app = express();\n";
const PARSER = 'app.use(express.json());\n';
const READER = "app.post('/x', (req, res) => res.json(req.body));\n";
const CATCHER = 'app.use((error, req, res, next) => res.status(500).end());\n';
const ROUTE = "app.get('/x', async (req, res) => res.end());\n";
const CAUGHT = `${EXPRESS}function log(req, res, next) { next(); }\n${CATCHER}`;
const SETUP =
  "function setup(server) { server.post('/x', (req, res) => res.json(req.body)); }\nsetup(app);\n";

const filename = path.resolve(
  import.meta.dirname,
  '../../../../../../engine/tests/fixtures/middlewareorder/inline.ts',
);

function valid(name: string, code: string) {
  return { name, code, filename };
}

function reported(name: string, messageId: string, code: string) {
  return { name, code, filename, errors: [{ messageId }] };
}

function late(name: string, code: string) {
  return reported(name, 'lateParser', code);
}

function early(name: string, code: string) {
  return reported(name, 'earlyHandler', code);
}

typescriptRuleTester().run('no-misplaced-middleware: how an app is created and shared', rule, {
  valid: [
    valid('no express at all', `const app = create();\n${READER}app.use(json());`),
    valid(
      'a private method of the app',
      `${EXPRESS}app.#post('/x', (req, res) => res.json(req.body));\n${PARSER}`,
    ),
    valid('an app from another call', `${EXPRESS.replace('express();', 'make.app();')}${READER}`),
    valid('a method picked at run time', `${EXPRESS.replace('();', '[kind]();')}${READER}`),
    valid(
      'a router of a nested express',
      `import express from 'express';\nconst app = lib.express.Router();\n${READER}${PARSER}`,
    ),
    valid('the app is stored in another object', `${EXPRESS}holder.app = app;\n${READER}${PARSER}`),
    valid(
      'an express Router reads what its app parsed',
      `import express, { Router } from 'express';\nconst app = Router();\n${READER}${PARSER}`,
    ),
    valid('a declared but unset app', `import express from 'express';\nlet app;\n${READER}`),
    valid(
      'a handler of a factory result',
      `import express from 'express';\nconst app = express()();\n${READER}${PARSER}`,
    ),
  ],
  invalid: [
    late('an exported app', `${EXPRESS.replace('const', 'export const')}${READER}${PARSER}`),
    late('module.exports', `${EXPRESS}${READER}${PARSER}module.exports = app;`),
    late('exports.app', `${EXPRESS}${READER}${PARSER}exports.app = app;`),
    late('other methods', `${EXPRESS}app.disable('etag');\n${READER}${PARSER}`),
    late(
      'import equals',
      `import express = require('express');\nimport Kind = Shapes.Kind;\nlet port;\nconst app = express();\n${READER}${PARSER}`,
    ),
    late(
      'a member of a required module',
      `const Router = require('express').Router;\nconst express = require('express');\nconst app = express();\n${READER}${PARSER}`,
    ),
    late('several paths', `${EXPRESS}${READER.replace("'/x'", "['/x', '/y']")}${PARSER}`),
  ],
});

typescriptRuleTester().run('no-misplaced-middleware: what runs before the parser', rule, {
  valid: [
    valid(
      'an unknown module may parse',
      `${EXPRESS}app.use((req, res, next) => gone(req, next));\n${READER}${PARSER}`.replace(
        'import',
        "import gone from './gone';\nimport",
      ),
    ),
    valid('a function that parses', `${EXPRESS}app.use(require(name));\n${READER}${PARSER}`),
    valid(
      'a member of a required module is not followed',
      `${EXPRESS}app.use(require('./routes/users').list);\n${READER}${PARSER}`,
    ),
    valid('an unknown value may parse', `${EXPRESS}app.use(unknown);\n${READER}${PARSER}`),
    valid('a value set later may parse', `${EXPRESS}let own;\napp.use(own);\n${READER}${PARSER}`),
    valid('a reader of nothing', `${EXPRESS}setup(app);\n${READER}${PARSER}`),
    valid('a setup that reads no body', `${EXPRESS}const setup = () => 1;\nsetup(app);\n${PARSER}`),
  ],
  invalid: [
    late('a setup function reads the body', `${EXPRESS}${SETUP}${PARSER}`),
    late('static files', `${EXPRESS}app.use(express.static('public'));\n${READER}${PARSER}`),
    late('required routes', `${EXPRESS}app.use(require('./routes/users'));\n${READER}${PARSER}`),
    late('a handler on this', `${EXPRESS}app.use(this.log);\n${READER}${PARSER}`),
    late(
      'an inline handler that calls an imported one',
      `import users from './routes/users';\n${EXPRESS}app.use((req, res, next) => users(req, next));\n${READER}${PARSER}`,
    ),
    late(
      'a named handler',
      `${EXPRESS}function log(req, res, next) { next(); }\napp.use(log);\n${READER}${PARSER}`,
    ),
  ],
});

typescriptRuleTester().run('no-misplaced-middleware: which error handlers are early', rule, {
  valid: [
    valid(
      'the handler before may raise from its module',
      `${EXPRESS}function check(req, res, next) { next(new Error('no')); }\napp.use(check);\n${CATCHER}${ROUTE}`,
    ),
    valid('a list of handlers is no path', `${CAUGHT}app.use([log]);`),
    valid('a list with a path and a handler is no path', `${CAUGHT}app.use(['/x', log]);`),
    valid('a setup before the handler', `${EXPRESS}setup(app);\n${CATCHER}${ROUTE}`),
    valid(
      'three parameters, one unpacked',
      `${EXPRESS}app.use((err, { body }, res) => res.end());`,
    ),
    valid('three other names', `${EXPRESS}app.use((err, name, res) => res.end());`),
  ],
  invalid: [
    early('a list of paths after the handler', `${CAUGHT}app.use(['/x', ['/y']], log);`),
    early('a list of paths with a gap', `${CAUGHT}app.use(['/x', , '/y'], log);`),
    early('a setup after the handler', `${EXPRESS}const setup = () => 1;\n${CATCHER}setup(app);`),
    early(
      'an imported handler before it',
      `import users from './controllers/users';\n${EXPRESS}app.use(users);\n${CATCHER}${ROUTE}`,
    ),
    reported(
      'three parameters marked as unused',
      'threeParameters',
      `${EXPRESS}app.use((err, _req, response) => response.end());`,
    ),
  ],
});
