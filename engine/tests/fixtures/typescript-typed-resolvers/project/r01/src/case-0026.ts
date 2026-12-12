import { createSchema } from 'graphql-yoga';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;
declare const ApolloServer: any;
const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
export const schema = createSchema({ typeDefs, resolvers: { View: { owner: (view: any) => owners.findOneBy({ id: view.id }) } } });
