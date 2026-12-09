import { Column, Entity, Index, JoinColumn, ManyToOne, OneToOne, PrimaryColumn, Unique, ViewEntity } from 'typeorm';
@Entity() class Profile { @OneToOne(() => User) @JoinColumn() user: User; }