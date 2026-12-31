import { describe, expect, it } from 'vitest';
import { evidenceIn } from '../test-support/evidence-in.mts';

function moduleConfiguring(chain: string): string {
  return `class AppModule { configure(consumer) { ${chain}; } }`;
}

describe('global auth guards in a Nest application', () => {
  it.each([
    moduleConfiguring('consumer.apply(AuthMiddleware).forRoutes("*")'),
    moduleConfiguring('consumer.apply(AuthMiddleware).exclude("health").forRoutes("*")'),
    'app.useGlobalGuards(new JwtGuard());',
    '@Module({ providers: [{ provide: APP_GUARD, useClass: JwtGuard }] }) class AppModule {}',
  ])('counts %s as guarding every route', (code) => {
    expect(evidenceIn('route-auth', code, 'app.module.ts')).toEqual(['g:nest']);
  });

  it.each([
    moduleConfiguring('consumer.apply(LoggerMiddleware).forRoutes("*")'),
    moduleConfiguring('router.forRoutes("*")'),
  ])('does not count %s as guarding', (code) => {
    expect(evidenceIn('route-auth', code, 'app.module.ts')).toEqual([]);
  });
});
