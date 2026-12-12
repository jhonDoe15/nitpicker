import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
@Entity() @Index({ properties: ['author', 'title'] }) class Book { @ManyToOne(() => Author) author!: Author; }