import { ApolloServer } from '@apollo/server';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;

const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
declare function sql(parts: TemplateStringsArray, ...values: unknown[]): Promise<unknown>;
const resolvers = { View: { owner: (view: any) => sql`select * from owners where id = ${view.id}`, both: async (view: any) => { await owners.find(); return owners.findOneBy({ id: view.id }); } } };
