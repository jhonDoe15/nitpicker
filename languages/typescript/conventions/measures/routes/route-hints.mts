const ROUTER_MODULES = /express|fastify|koa-router|@koa\/router|restify|hono|@fastify\/[^'"\x60]+/u;
const NEST_MODULE = /@nestjs\/common/u;
const GUARD_WORDS = ['APP_GUARD', 'useGlobalGuards', 'forRoutes'].join('|');

function loadedModule(names: RegExp): RegExp {
  return new RegExp(
    String.raw`(?:from|import|[(>]|\*/|//.*\n)\s*(['"\x60])(?:${names.source})\1`,
    'u',
  );
}

const LOADS_ROUTER = loadedModule(ROUTER_MODULES);
const LOADS_NEST = loadedModule(NEST_MODULE);
const CONTROLLER = '@Controller';
const GUARD_NAME = new RegExp(String.raw`(?<![\w$'"\x60])(?:${GUARD_WORDS})(?![\w$'"])`, 'u');

/** Whether a script may declare routes or guards: a quoted name that nothing loads is only text. */
export function mayDeclareRoutes(text: string): boolean {
  return (
    LOADS_ROUTER.test(text) ||
    GUARD_NAME.test(text) ||
    (text.includes(CONTROLLER) && LOADS_NEST.test(text))
  );
}
