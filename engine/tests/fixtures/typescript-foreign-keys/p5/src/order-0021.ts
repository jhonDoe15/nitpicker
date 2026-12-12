import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
@Entity() class Book { @Index() @ManyToOne(() => Author) author!: Author; }