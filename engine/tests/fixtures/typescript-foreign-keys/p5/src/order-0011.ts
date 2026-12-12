import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
@Entity() @Unique({ properties: 'author' }) class Book { @ManyToOne(() => Author) author!: Author; }