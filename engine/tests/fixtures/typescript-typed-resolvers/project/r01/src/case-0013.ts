import { FieldResolver, Resolver, Root } from 'type-graphql';
import { Repository } from 'typeorm';
import { View } from './views';
import { Owner } from './store';
declare const owners: Repository<Owner>;

@Resolver(() => View)
export class ViewFields {
  @FieldResolver() owner(@Root() view: View) { return view.owner; }
}
