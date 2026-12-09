import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
@Entity() class Book { @Unique() @ManyToOne(() => Author) author!: Author; }