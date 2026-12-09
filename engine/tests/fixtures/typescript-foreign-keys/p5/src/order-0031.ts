import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
import { EntitySchema } from '@mikro-orm/core';
export const Book = new EntitySchema({ name: 'Book', properties: { author: { kind: 'm:1', entity: 'Author' } } });