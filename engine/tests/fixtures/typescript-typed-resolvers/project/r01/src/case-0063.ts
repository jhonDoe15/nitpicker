import { ApolloServer } from 'apollo-server-express';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;

const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
new ApolloServer({ typeDefs, resolvers: { View: { owner: (view: any) => owners.findOneBy({ id: view.id }) } } });
