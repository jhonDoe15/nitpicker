import Fastify from 'fastify';
import mercurius from 'mercurius';

import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;
declare const ApolloServer: any;
const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
const app = Fastify(); app.register(mercurius, { schema: typeDefs, resolvers: { View: { owner(view: any) { return owners.findOneBy({ id: view.id }); } } } });
