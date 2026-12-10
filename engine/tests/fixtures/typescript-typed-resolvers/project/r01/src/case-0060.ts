import { ApolloServer } from '@apollo/server';
import { Repository } from 'typeorm';
import { Owner } from './store';
declare const owners: Repository<Owner>;

const typeDefs = `type View { id: ID! owner: Owner } type Profile { id: ID! owner: Owner } type Query { views: [View!]! }`;
const resolvers = { View: { __resolveReference: (view: any) => owners.findOneBy({ id: view.id }), ["owner"]: (view: any) => owners.findOneBy({ id: view.id }), 1: (view: any) => owners.findOneBy({ id: view.id }), [`tpl`]: (view: any) => owners.findOneBy({ id: view.id }), [rateKey]: (view: any) => owners.findOneBy({ id: view.id }), owner2: function (view: any) { return owners.findOneBy({ id: view.id }); }, owner3: ((view: any) => owners.findOneBy({ id: view.id })) as any, owner4: { resolve(view: any) { return owners.findOneBy({ id: view.id }); }, subscribe: (view: any) => owners.find() }, owner5: { "resolve": (view: any) => owners.findOneBy({ id: view.id })! }, owner6: owners, get owner7() { return owners.find(); } }, "View": { other: (view: any) => owners.find() }, Mutation: { run: () => owners.find() }, Subscription: { run: () => owners.find() }, Profile: { owner: (view: any) => owners.find() } };
declare const rateKey: string;
