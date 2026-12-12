import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
@Entity() class Book { @ManyToOne(() => Author, { index: true }) author!: Author; }