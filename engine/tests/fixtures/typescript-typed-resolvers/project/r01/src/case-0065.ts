import { ApolloServer } from '@apollo/server';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;

const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
const resolvers = { Tag: { owner: () => owners.find() }, Spaced: { owner: () => owners.find() }, JsOnly: { owner: () => owners.find() }, Solo: { owner: () => owners.find() }, Pair: { owner: () => owners.find() }, Wrapped: { owner: () => owners.find() } };
