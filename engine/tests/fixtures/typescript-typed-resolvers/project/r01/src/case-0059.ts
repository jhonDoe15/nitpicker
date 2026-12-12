import { ApolloServer } from '@apollo/server';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;

const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
const resolvers = { View: { owner: (view: any) => owners.findOneBy({ id: view.id }) } } satisfies object;
const fieldResolvers = { View: { owner: (view: any) => owners.findOneBy({ id: view.id }) } } as object;
const myRESOLVERS = { View: { owner: (view: any) => owners.findOneBy({ id: view.id }) } };
const resolversMap = { View: { owner: (view: any) => owners.findOneBy({ id: view.id }) } };
let late; late = { View: { owner: (view: any) => owners.findOneBy({ id: view.id }) } };
