import { Column, Entity, Index, JoinColumn, ManyToOne, OneToOne, PrimaryColumn, Unique, ViewEntity } from 'typeorm';
@Entity() class Order { @Index() @ManyToOne(() => Customer) customer: Customer; }