import { PrismaClient } from '@prisma/client';
import { ApolloServer } from '@apollo/server';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;

const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
declare const db: PrismaClient;
const resolvers = { View: { owner: (view: any) => db.user.findUnique({ where: { id: view.id } }), all: (view: any) => db.user.findMany() } };
new ApolloServer({ typeDefs, resolvers });
