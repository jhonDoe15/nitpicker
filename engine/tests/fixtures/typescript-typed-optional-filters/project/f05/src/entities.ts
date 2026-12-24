import { AfterLoad, AfterRemove, BeforeUpdate, Column, Entity, ManyToOne, PrimaryColumn } from 'typeorm';
import { PrimaryGeneratedColumn, Unique, UpdateDateColumn, VersionColumn } from 'typeorm';
@Entity()
export class User {
  @PrimaryGeneratedColumn() id!: number;
  @Column({ unique: true }) email!: string;
  @Column() name!: string;
  @Column() teamId!: number;
  @Column() workspaceId!: string;
  @Column() status!: string;
  @Column({ nullable: true }) nickname!: string | null;
  @Column() tags!: string[];
}
@Entity()
export class Code {
  @PrimaryColumn() slug!: string;
  @Column() label!: string;
}
@Entity()
export class BigThing {
  @PrimaryGeneratedColumn('increment', { type: 'bigint' }) id!: string;
}
@Entity()
export class Token {
  @PrimaryGeneratedColumn('uuid') id!: string;
}
@Entity()
export class Member {
  @PrimaryColumn() teamId!: number;
  @PrimaryColumn() userId!: number;
}
@Entity()
export class Note {
  @PrimaryGeneratedColumn() id!: number;
  @Column() email!: string;
  @Column() ownerId!: number;
}
@Entity()
export class Category {
  @PrimaryGeneratedColumn() id!: number;
  @Column() parentId!: number;
  @ManyToOne(() => Category) parent!: Category;
}
@Entity()
export class Price {
  @PrimaryGeneratedColumn() id!: number;
  @Column({ type: 'decimal', unique: true }) amount!: number;
}
@Entity()
@Unique(['code'])
export class Coupon {
  @PrimaryGeneratedColumn() id!: number;
  @Column() code!: string;
}
@Entity()
export class Versioned {
  @PrimaryGeneratedColumn() id!: number;
  @VersionColumn() version!: number;
}
@Entity()
export class Stamped {
  @PrimaryGeneratedColumn() id!: number;
  @UpdateDateColumn() updatedAt!: Date;
}
@Entity()
export class Hooked {
  @PrimaryGeneratedColumn() id!: number;
  @BeforeUpdate() touch() {}
}
@Entity()
export class Cleaned {
  @PrimaryGeneratedColumn() id!: number;
  @AfterRemove() clean() {}
}
@Entity()
export class Loaded {
  @PrimaryGeneratedColumn() id!: number;
  @AfterLoad() fill() {}
}
export class Plain {
  id!: number;
}
