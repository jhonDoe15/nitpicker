import { ApolloServer } from '@apollo/server';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;

const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View] }`;
const resolvers = { View: { owner: { resolve: async (view: any) => owners.findOneBy({ id: view.id }) } } };
new ApolloServer({ typeDefs, resolvers });
