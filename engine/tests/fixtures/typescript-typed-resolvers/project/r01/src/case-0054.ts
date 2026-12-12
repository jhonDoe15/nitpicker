import { Parent, ResolveField, ResolveProperty, Resolver, Query, Root as NestRoot } from '@nestjs/graphql';
import { Repository } from 'typeorm';
import axios from 'axios';
import { View, Tag, Solo, Pair, Wrapped, Spaced } from './views';
import { Owner, ViewService } from './store';
declare const loaders: { owner: { load(id: string): Promise<Owner>; loadMany(ids: string[]): Promise<Owner[]> } };
declare const context: { cache: { get(id: string): Promise<Owner> } };
declare const rate: number;

@Resolver(() => View)
export class ViewFields {
  constructor(private readonly viewService: ViewService, private readonly ownerRepository: Repository<Owner>, private readonly prisma: any, private readonly ownerLoader: Repository<Owner>) {}
@ResolveField() async owner(@Parent() view: View) { const a = await this.ownerRepository.findOneBy({ id: view.id }); const b = await this.viewService.ownerOf(view.id); return a ?? b; }
}
