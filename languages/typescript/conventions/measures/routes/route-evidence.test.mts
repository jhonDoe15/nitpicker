import { describe, expect, it } from 'vitest';
import { evidenceIn } from '../test-support/evidence-in.mts';

const EXPRESS = "import express, { Router } from 'express';\nimport * as f from 'fastify';\n";

function routes(code: string): readonly string[] {
  return evidenceIn('route-auth', `${EXPRESS}${code}`, 'routes.ts');
}

function handlerWith(decorators: string): readonly string[] {
  const text = `import { Get } from '@nestjs/common';
    import * as nest from '@nestjs/common';
    import { Controller } from '@nestjs/common';
    @Controller() class A { @Get() ${decorators} list() {} }`;
  return evidenceIn('route-auth', text, 'a.controller.ts').filter((entry) => entry !== 'h:nest#1');
}

describe('the routers a file registers routes on', () => {
  it.each([
    ['express()'],
    ['express.Router()'],
    ['express() as any'],
    ['(express as any).Router()'],
    ['express!.Router()'],
    ['new Router()'],
  ])('include one made by %s', (made) => {
    expect(routes(`const app = ${made};\napp.get('/a', handler);`)).toEqual(['h:route#1']);
  });

  it.each([
    ['another factory of the framework', 'const app = express.static();'],
    ['a function that is not imported', 'const app = Fastify();'],
    ['a value that is not a call', 'const app = express;'],
    ['a call on another call', 'const app = make().Router();'],
    ['a declaration without a value', 'let app;'],
    ['a destructured value', 'const { app } = express();'],
  ])('leave out %s', (_name, made) => {
    expect(routes(`${made}\napp.get('/a', handler);`)).toEqual([]);
  });

  it.each([
    ['Router', ['h:route#1']],
    ['f.FastifyInstance', ['h:route#1']],
    ['other.Router', []],
    ['a.b.Router', []],
    ['Request', []],
    ['string', []],
  ])('are read from a parameter of type %s', (type, evidence) => {
    expect(routes(`function add(app: ${type}) { app.get('/a', handler); }`)).toEqual(evidence);
  });

  it('include the instance a registered plugin receives', () => {
    expect(
      routes("const app = f.fastify();\napp.register((child) => { child.get('/a', handler); });"),
    ).toEqual(['h:route#1']);
    expect(
      routes(
        "const app = f.fastify();\napp.register(({ child }) => { child.get('/a', handler); });",
      ),
    ).toEqual([]);
    expect(
      routes("const app = f.fastify();\napp.register(function (c) { c.get('/a', handler); });"),
    ).toEqual(['h:route#1']);
    expect(routes("app.register((child) => { child.get('/a', handler); });")).toEqual([]);
  });

  it('are not looked for without a web framework import', () => {
    const add = "function add(app: Router) { app.get('/a', handler); }";

    expect(evidenceIn('route-auth', `import { Router } from 'express';\n${add}`, 'a.ts')).toEqual([
      'h:route#1',
    ]);
    expect(evidenceIn('route-auth', `import { Router } from 'hono-like';\n${add}`, 'a.ts')).toEqual(
      [],
    );
  });
});

describe('the routes of a router', () => {
  it.each([
    ["app.get('/a', handler)", ['h:route#1']],
    ["app.get('', handler)", ['h:route#1']],
    ["app.get('/health', handler)", ['h:route#1', 'p:route#1']],
    ["app.get('name', handler)", []],
    ['app.get(5, handler)', []],
    ['app.get(name, handler)', []],
    ["app.get('/a')", []],
    ["app.get('/a', 'text')", []],
    ["app.get('/a', { schema })", []],
    ["app.listen('/a', handler)", []],
    ["app['get']('/a', handler)", []],
    ["make().get('/a', handler)", []],
    ["other.get('/a', handler)", []],
  ])('are read from %s', (call, evidence) => {
    expect(routes(`const app = express();\n${call};`)).toEqual(evidence);
  });

  it.each([
    ['requireAuth', 'requireAuth'],
    ['auth.guard', 'guard'],
    ["session({ secret: 'a' })", 'session'],
    ['[log, , requireAuth]', 'requireAuth'],
    ['{ preHandler: [requireAuth] }', 'requireAuth'],
    ["{ ...shared, 'onRequest': requireAuth }", 'requireAuth'],
  ])('carry the auth middleware %s', (middleware, shape) => {
    expect(routes(`const app = express();\napp.get('/a', ${middleware}, handler);`)).toEqual([
      'h:route#1',
      'a:route#1',
      `s:route:${shape}#1`,
    ]);
  });

  it.each([['log'], ["auth['guard']"], ['{ schema: requireAuth }'], ['{ ...requireAuth }']])(
    'take no auth from %s',
    (middleware) => {
      expect(routes(`const app = express();\napp.get('/a', ${middleware}, handler);`)).toEqual([
        'h:route#1',
      ]);
    },
  );

  it('carry the middleware the router uses before them', () => {
    const code = "app.get('/a', handler);\napp.use('/b', requireAuth);\napp.get('/b', handler);";

    expect(routes(`const app = express();\n${code}`)).toEqual([
      'h:route#1',
      'h:route#2',
      'a:route#2',
      's:route:requireAuth#2',
    ]);
  });
});

describe('the decorators of a Nest handler', () => {
  it.each([
    ['@Roles', ['a:nest#1', 's:nest:Roles#1']],
    ['@nest.Auth()', ['a:nest#1', 's:nest:Auth#1']],
    [
      "@Auth({ permission: 1, 'any': 2, [key]: 3, ...rest })",
      ['a:nest#1', 's:nest:Auth__any__key__permission#1'],
    ],
    ['@Auth({ 5: 1 })', ['a:nest#1', 's:nest:Auth#1']],
    ['@UseGuards(ThrottlerGuard)', []],
    ['@UseGuards(guards.Jwt)', ['a:nest#1', 's:nest:UseGuards#1']],
    ['@SkipAuth()', ['p:nest#1']],
    [
      '@Auth({ auth: false })',
      ['a:nest#1', 'p:nest#1', 's:nest:Auth__auth#1', 'sp:nest:Auth__auth#1'],
    ],
    ["@nest['Auth']()", []],
    ['@make()()', []],
    ['@Header()', []],
  ])('read %s', (decorators, evidence) => {
    expect(handlerWith(decorators)).toEqual(evidence);
  });

  it('count only on a class with the controller decorator of Nest', () => {
    const get = "import { Controller, Get } from '@nestjs/common';\n";

    expect(
      evidenceIn('route-auth', `${get}@Controller class A { @Get list() {} }`, 'a.ts'),
    ).toEqual(['h:nest#1']);
    expect(
      evidenceIn('route-auth', `${get}@nest.Controller() class A { @Get() list() {} }`, 'a.ts'),
    ).toEqual([]);
  });
});
