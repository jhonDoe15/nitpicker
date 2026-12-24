import { ApolloServer } from '@apollo/server';
declare const ownerRepository: any;
const typeDefs = `type View { id: ID! } type Query { views: [View!]! }`;
const resolvers = { View: { owner: (view: any) => ownerRepository.createQueryBuilder().relation("posts").of(view).loadMany() } };
new ApolloServer({ typeDefs, resolvers });
