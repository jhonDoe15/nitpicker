import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
@Entity() @Index({ properties: ['title', 'author'] }) class Book { @ManyToOne(() => Author) author!: Author; }