import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './handler-entity-type.mts';
import { typedProject, writeCustomPrismaClient } from '../contracts/test-support/typed-project.mts';

const { write, tester, folder } = typedProject('nitpicker-handler-entity-');
const CUSTOM_PRISMA = writeCustomPrismaClient(write);

write(
  'src/main/features/users/user.entity.ts',
  [
    "import { BaseEntity, Column, Entity } from 'typeorm';",
    '@Entity()',
    'export class UserEntity extends BaseEntity { @Column() email = ""; }',
    'export class AdminEntity extends UserEntity {}',
    '@Entity()',
    'export class Audit { @Column() at = 0; }',
    'export class UserView { email = ""; }',
    '',
  ].join('\n'),
);
write(
  'src/main/features/users/models.ts',
  [
    "import { Model } from 'sequelize';",
    "import type { HydratedDocument } from 'mongoose';",
    'export class Invoice extends Model {}',
    'export class Audit extends Model {}',
    'export type ProfileDocument = HydratedDocument<{ name: string }>;',
    'export interface Cat { name: string }',
    'export type CatDocument = HydratedDocument<Cat>;',
    '',
  ].join('\n'),
);

const ENTITIES =
  "import { UserEntity, AdminEntity, Audit, UserView } from '../users/user.entity';\nimport { Invoice, type CatDocument, type ProfileDocument } from '../users/models';\n";
const PRISMA =
  "import { PrismaClient, type Post, type Prisma } from '@prisma/client';\nconst db = new PrismaClient();\n";
const NEST = "import { Body, Controller, Get, Post } from '@nestjs/common';\n";
const EXPRESS = "import type { Request, Response } from 'express';\n";

type ExpectedError = { messageId: string; data: Record<string, string> };
type SourceCase = { filename: string; code: string };

function source(code: string, options?: { file?: string; errors?: undefined }): SourceCase;
function source(
  code: string,
  options: { file?: string; errors: ExpectedError[] },
): SourceCase & { errors: ExpectedError[] };
function source(
  code: string,
  { file = 'handler.ts', errors }: { file?: string; errors?: ExpectedError[] | undefined } = {},
): SourceCase | (SourceCase & { errors: ExpectedError[] }) {
  const filename = write(`src/main/features/${folder('h')}/${file}`, code);
  return { filename, code, ...(errors === undefined ? {} : { errors }) };
}

function entity(site: string, name: string, orm: string): ExpectedError {
  return { messageId: 'entity', data: { site, entity: name, orm } };
}

tester.run('handler-entity-type', rule, {
  valid: [
    source(
      `${ENTITIES}${NEST}@Controller('users')\nexport class UsersController { @Get() list(): Promise<UserView[]> { return Promise.resolve([]); } helper(): UserEntity { return new UserEntity(); } }`,
    ),
    source(
      `${ENTITIES}${EXPRESS}export function show(req: Request, res: Response): void { res.json({ email: String(req.body) }); }`,
    ),
    source(`${ENTITIES}export function load(): UserEntity { return new UserEntity(); }`),
    source(
      `${ENTITIES}${NEST}@Controller('users')\nexport class UsersController { @Get() list(): Promise<Partial<UserView>[]> { return Promise.resolve([]); } }`,
    ),
    source(
      `${ENTITIES}${NEST}@Controller('users')\nexport class UsersController { @Get() list(): Promise<{ email: string }[]> { return Promise.resolve([]); } }`,
    ),
    source(
      `${ENTITIES}import { NextResponse } from 'next/server';\nexport async function GET(): Promise<NextResponse<UserView>> { return NextResponse.json(new UserView()); }`,
      { file: 'route.ts' },
    ),
    source(`${ENTITIES}export function GET(): UserEntity { return new UserEntity(); }`),
    source(
      `${ENTITIES}import type { User } from '@prisma/client';\nexport function view(user: User): { email: string } { return { email: user.email }; }`,
    ),
  ],
  invalid: [
    source(
      `${ENTITIES}${NEST}@Controller('users')\nexport class UsersController {\n  @Get() list(): Promise<UserEntity[]> { return Promise.resolve([]); }\n  @Post() create(@Body() body: Audit): void { void body; }\n}`,
      {
        errors: [
          entity('UsersController.list', 'UserEntity', 'TypeORM'),
          entity('UsersController.create', 'Audit', 'TypeORM'),
        ],
      },
    ),
    source(
      `${ENTITIES}${EXPRESS}export function show(req: Request, res: Response): void { res.json(new AdminEntity()); }`,
      { errors: [entity('res.json(...)', 'AdminEntity', 'TypeORM')] },
    ),
    source(
      `${ENTITIES}import { NextResponse } from 'next/server';\nexport async function GET(): Promise<NextResponse<Invoice[]>> { return NextResponse.json([new Invoice()]); }`,
      {
        file: 'route.ts',
        errors: [
          entity('GET', 'Invoice', 'Sequelize'),
          entity('NextResponse.json(...)', 'Invoice', 'Sequelize'),
        ],
      },
    ),
    source(
      `${ENTITIES}import type { Context } from 'koa';\nexport function show(ctx: Context, profile: ProfileDocument): void { ctx.body = profile; }`,
      { errors: [entity('ctx.body =', 'Document', 'Mongoose')] },
    ),
    source(
      `${ENTITIES}import type { User } from '@prisma/client';\nexport const POST = async (): Promise<Response> => Response.json([] as User[]);`,
      { file: 'route.ts', errors: [entity('Response.json(...)', 'User', 'Prisma')] },
    ),
    source(
      `${PRISMA}${NEST}@Controller('posts')\nexport class PostsController {\n  @Get() list(): Promise<Post[]> { return db.post.findMany(); }\n  @Get('one') one(): Promise<Post | null> { return db.post.findFirst(); }\n  @Get('inferred') inferred() { return db.post.findMany(); }\n  @Get('payload') payload(): Promise<Prisma.PostGetPayload<{}>[]> { return db.post.findMany(); }\n}`,
      {
        errors: [
          entity('PostsController.list', 'Post', 'Prisma'),
          entity('PostsController.one', 'Post', 'Prisma'),
          entity('PostsController.inferred', 'Post', 'Prisma'),
          entity('PostsController.payload', 'Post', 'Prisma'),
        ],
      },
    ),
    source(
      `${PRISMA}import { NextResponse } from 'next/server';\nexport async function GET(): Promise<NextResponse<Post[]>> { return NextResponse.json(await db.post.findMany()); }\nexport const POST = async (): Promise<Response> => Response.json(await db.post.findFirst());`,
      {
        file: 'route.ts',
        errors: [
          entity('GET', 'Post', 'Prisma'),
          entity('NextResponse.json(...)', 'Post', 'Prisma'),
          entity('Response.json(...)', 'Post', 'Prisma'),
        ],
      },
    ),
    source(
      `${ENTITIES}import type { Context } from 'koa';\nexport function show(ctx: Context, cat: CatDocument): void { ctx.body = cat; }`,
      { errors: [entity('ctx.body =', 'Cat', 'Mongoose')] },
    ),
    source(
      `${NEST}import type { Account } from '${CUSTOM_PRISMA}';\n@Controller('accounts')\nexport class AccountsController { @Get() list(): Promise<Account[]> { return Promise.resolve([]); } }`,
      { errors: [entity('AccountsController.list', 'Account', 'Prisma')] },
    ),
    source(
      `${ENTITIES}import { Audit as Ledger } from '../users/models';\n${NEST}@Controller('users')\nexport class UsersController {\n  @Get() list(): Promise<(Audit | Ledger | UserEntity)[]> { return Promise.resolve([]); }\n}`,
      {
        errors: [
          entity('UsersController.list', 'Audit', 'Sequelize'),
          entity('UsersController.list', 'UserEntity', 'TypeORM'),
        ],
      },
    ),
  ],
});

typescriptRuleTester().run('handler-entity-type without type information', rule, {
  valid: ['export class Users { list(): UserEntity[] { return []; } }'],
  invalid: [],
});

tester.run('handler-entity-type shapes that are not routes or responses', rule, {
  valid: [
    source(
      `${ENTITIES}class Response { static json(body: unknown): void { void body; } }\nResponse.json(new UserEntity());`,
    ),
    source(`${ENTITIES}export default function (): UserEntity { return new UserEntity(); }`, {
      file: 'route.ts',
    }),
    source(`${ENTITIES}export const [GET] = (): UserEntity[] => [];`, { file: 'route.ts' }),
    source(`${ENTITIES}export let GET: () => UserEntity;\nlet total = 0;\ntotal = 1;`, {
      file: 'route.ts',
    }),
    source(
      `${NEST}declare const Mixed: new () => { a: string } & { b: number };\nexport class Row extends Mixed {}\n@Controller('rows')\nexport class RowsController { @Get() one(): Row { return new Row(); } }`,
    ),
  ],
  invalid: [
    source(
      `${ENTITIES}${NEST}export default @Controller('users') class { @Get() list(): Promise<UserEntity[]> { return Promise.resolve([]); } }`,
      { errors: [entity('controller.list', 'UserEntity', 'TypeORM')] },
    ),
  ],
});

write(
  'node_modules/@mikro-orm/core/index.d.ts',
  'export declare function Entity(): ClassDecorator;\n',
);
write(
  'src/main/features/users/team.entity.ts',
  "import { Entity } from '@mikro-orm/core';\n@Entity()\nexport class Team { name = ''; }\n",
);

tester.run('handler-entity-type: an ORM split over several packages', rule, {
  valid: [],
  invalid: [
    source(
      `import { Team } from '../users/team.entity';\n${EXPRESS}export function getTeam(req: Request, res: Response): void { res.json(new Team()); }`,
      { errors: [entity('res.json(...)', 'Team', 'MikroORM')] },
    ),
  ],
});
