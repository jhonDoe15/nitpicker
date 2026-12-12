import express from 'express-none';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;
declare const ApolloServer: any;
const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
const resolvers = { View: { owner: (view: any) => owners.findOneBy({ id: view.id }) } };
