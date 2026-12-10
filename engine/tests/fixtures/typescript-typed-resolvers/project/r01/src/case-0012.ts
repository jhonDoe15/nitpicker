import { Parent, ResolveField, ResolveProperty, Resolver, Query, Root as NestRoot } from '@nestjs/graphql';
import { Repository } from 'typeorm';
import axios from 'axios';
import { View, Tag, Solo, Pair, Wrapped, Spaced } from './views';
import { Owner, ViewService } from './store';
declare const loaders: { owner: { load(id: string): Promise<Owner>; loadMany(ids: string[]): Promise<Owner[]> } };
declare const context: { cache: { get(id: string): Promise<Owner> } };
declare const rate: number;

@Resolver(() => Owner)
export class OwnerFields {
  constructor(private readonly viewService: ViewService) {}
  @ResolveField() async current(@Parent() owner: Owner) { return this.viewService.ownerOf(owner.id); }
}
