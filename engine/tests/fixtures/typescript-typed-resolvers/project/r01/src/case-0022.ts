import { FieldResolver, Resolver, Root } from 'type-graphql';
import { Repository } from 'typeorm';
import { View } from './views';
import { Owner } from './store';
declare const owners: Repository<Owner>;

@Resolver((of) => View)
export class ViewFields {
  @FieldResolver() async owner(@Root() view: View) { return owners.findOneBy({ id: view.id }); }
}
