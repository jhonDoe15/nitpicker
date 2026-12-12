import { ApolloServer } from '@apollo/server';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;

const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
export default { resolvers: { View: { owner: (view: any) => owners.findOneBy({ id: view.id }) } }, "resolvers": { View: { owner: (view: any) => owners.find() } }, other: { View: { owner: (view: any) => owners.find() } } };
