import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';
@Entity() class Book { @ManyToOne(() => Author, { createForeignKeyConstraint: false }) author!: Author; }