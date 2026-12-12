import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
@Entity() class Book { @PrimaryKey() @ManyToOne(() => Author) author!: Author; }