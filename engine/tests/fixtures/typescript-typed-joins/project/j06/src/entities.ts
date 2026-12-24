import { Collection, Ref } from '@mikro-orm/core';
import { Model, NonAttribute } from 'sequelize';
export class Tag { id!: number; }
export class Option { id!: number; tags!: Tag[]; notes!: Tag[]; }
export class Customer { id!: number; addresses!: Tag[]; }
export class Item { id!: number; options!: Option[]; labels!: Tag[]; order!: Order; }
export class Order {
  id!: number;
  items!: Item[];
  payments!: Tag[];
  customer!: Customer;
  lazyItems!: Promise<Item[]>;
}
export class Book { id!: number; }
export class Author { id!: number; books = new Collection<Book>(); prizes!: Collection<Book>; mentor!: Ref<Author>; }
export class Line extends Model { declare id: number; }
export class Invoice extends Model {
  declare lines?: NonAttribute<Line[]>;
  declare refunds?: NonAttribute<Line[]>;
  declare buyer?: NonAttribute<Line>;
}
