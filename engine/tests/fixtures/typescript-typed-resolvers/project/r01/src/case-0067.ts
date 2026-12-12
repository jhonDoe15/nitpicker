import { ApolloServer } from '@apollo/server';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;

const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
const resolvers = { View: { owner: (view: any) => { const inner = { View: { nested: () => owners.find() } }; return owners.findOneBy({ id: view.id }); } } };
const { resolvers: renamed = { View: { owner: () => owners.find() } } } = {} as any;
