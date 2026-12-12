import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
@Entity() class Book { @ManyToOne({ entity: () => Author, index: 'book_author' }) author!: Author; }