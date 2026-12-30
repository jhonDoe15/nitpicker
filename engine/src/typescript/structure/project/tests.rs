use super::persistence::Persistence::{self, DataAccess, Entity};
use super::persistence::persistence;
use crate::typescript::structure::reuse::modules::{dynamic_imports, imports};
use crate::typescript::tree::Tree;
use crate::typescript::with_parsed;

fn persistence_of(code: &str) -> Option<Persistence> {
    with_parsed("a.ts", code, |file| {
        persistence(&imports(file), &dynamic_imports(file.halves, &Tree::of(file.program)))
    })
}

#[test]
fn a_module_that_defines_entities_or_tables_is_an_entity() {
    for code in [
        "import { Entity, Column } from 'typeorm';",
        "import { Entity, Property } from '@mikro-orm/core';",
        "import { pgTable, text } from 'drizzle-orm/pg-core';",
        "import { Schema, model } from 'mongoose';",
        "import { Table, Model } from 'sequelize-typescript';",
    ] {
        assert_eq!(persistence_of(code), Some(Entity), "{code}");
    }
}

#[test]
fn a_module_that_uses_a_database_client_or_a_session_accesses_data() {
    for code in [
        "import { Pool } from 'pg';",
        "import {} from 'pg';",
        "import { PrismaClient } from '@prisma/client';",
        "import { DataSource } from 'typeorm';",
        "import { InjectRepository } from '@nestjs/typeorm';",
        "import { eq } from 'drizzle-orm';",
        "import client from 'knex';",
        "import { DynamoDBDocumentClient } from '@aws-sdk/lib-dynamodb';",
        "const load = () => import('ioredis');",
    ] {
        assert_eq!(persistence_of(code), Some(DataAccess), "{code}");
    }
}

#[test]
fn read_models_mappings_types_values_and_other_packages_access_no_data() {
    for code in [
        "import { Role, Prisma } from '@prisma/client';",
        "import { Types, isValidObjectId } from 'mongoose';",
        "import { ViewEntity, ViewColumn } from 'typeorm';",
        "import { Column } from 'typeorm';",
        "import type { User } from '@prisma/client';",
        "import { type PrismaClient } from '@prisma/client';",
        "import client from 'axios';",
        "import { x } from 'pgx';",
        "import 'pg';",
        "",
    ] {
        assert_eq!(persistence_of(code), None, "{code}");
    }
}
