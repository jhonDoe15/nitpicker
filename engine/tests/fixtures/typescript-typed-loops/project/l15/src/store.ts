import { Entity, Column, ManyToOne, OneToMany, ManyToMany } from 'typeorm';
@Entity()
export class Customer { @Column() name = ""; }
@Entity()
export class Order {
  @Column() total = 0;
  @ManyToOne(() => Customer, { lazy: true }) customer!: Promise<Customer>;
  @ManyToOne(() => Customer) buyer!: Customer;
  @OneToMany(() => Customer, (c: Customer) => c) lines!: Promise<Customer[]>;
  @OneToMany(() => Customer, (c: Customer) => c, { lazy: true }) payments!: Promise<Customer[]>;
  @ManyToMany(() => Customer, undefined, { lazy: true }) refunds!: Promise<Customer[]>;
}
@Entity()
export class Basket {
  @OneToMany(() => Customer, (c: Customer) => c, { eager: true }) items!: Customer[];
  @OneToMany(() => Customer, (c: Customer) => c, { lazy: true }) lines!: Promise<Customer[]>;
  @ManyToOne(() => Customer, { lazy: true }) owner!: Promise<Customer>;
}
