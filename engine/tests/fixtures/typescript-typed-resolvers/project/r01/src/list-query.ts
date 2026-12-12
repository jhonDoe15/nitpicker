import { Query, Resolver, Field } from '@nestjs/graphql';
import { View, Tag, Solo, Pair, Wrapped } from './views';
declare function Other(...args: any[]): any;
export class ViewsResolver {
  @Query(() => [View]) views() { return []; }
  @Query(() => ([Wrapped])) wrapped() { return []; }
  @Query(() => [Pair, Pair]) pairs() { return []; }
  @Other(() => [Solo]) solos() { return []; }
  @Query(function () { return [Solo]; }) more() { return []; }
}
export const sdl = `type Query { tags: [Tag!]! }`;
export const spaced = 'type Query { spaced:[ Spaced ! ] }';
