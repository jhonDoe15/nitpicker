import { Column, Entity, Index, JoinColumn, ManyToOne, OneToOne, PrimaryColumn, Unique, ViewEntity } from 'typeorm';
@ViewEntity() class OrderView { @ManyToOne(() => Customer) customer: Customer; }