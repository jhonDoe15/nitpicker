//! Which object a class or a function of a package gives.
use super::things::Lib;

fn is_prisma(package: &str) -> bool {
    package.starts_with("@prisma/client") || package.starts_with('.') || package.contains("prisma")
}

/// The object of `new Name(..)`, of a parameter of type `Name`, and of a class that extends `Name`.
pub fn class(package: &str, name: &str) -> Option<Lib> {
    let name = name.strip_prefix("default.").unwrap_or(name);
    let last = name.rsplit('.').next().unwrap_or(name);
    let found = match (package, last) {
        (_, "PrismaClient") if is_prisma(package) => Lib::Prisma,
        (_, "TransactionClient") if is_prisma(package) => Lib::PrismaTx,
        ("pg", "Pool") | ("@neondatabase/serverless", "Pool") => Lib::PgPool,
        ("pg", "PoolClient") => Lib::PgConnection,
        ("pg", "Client") => Lib::PgClient,
        ("mysql2/promise" | "mysql2", "Pool") => Lib::MysqlPool,
        ("mysql2/promise" | "mysql2", "PoolConnection") => Lib::MysqlConnection,
        ("typeorm", "DataSource" | "Connection") => Lib::TypeormSource,
        ("typeorm", "EntityManager") => Lib::TypeormManager,
        ("typeorm", "Repository" | "TreeRepository") => Lib::TypeormRepository,
        ("typeorm", "QueryRunner") => Lib::TypeormRunner,
        ("knex", "Knex") => Lib::Knex,
        ("knex", "Transaction") => Lib::KnexTx,
        ("mongodb", "Collection") => Lib::MongoCollection,
        ("mongodb", "Db") => Lib::MongoDb,
        ("mongodb", "MongoClient") => Lib::MongoClient,
        ("mongoose", "Model") => Lib::MongooseModel,
        ("@supabase/supabase-js", "SupabaseClient") => Lib::Supabase,
        ("resend", "Resend") => Lib::Resend,
        ("nodemailer", "Transporter") => Lib::Nodemailer,
        ("stripe", "default" | "Stripe" | "") => Lib::Stripe,
        ("twilio", "Twilio") => Lib::Twilio,
        ("postmark", "ServerClient") => Lib::Postmark,
        ("@slack/web-api", "WebClient") => Lib::Slack,
        ("bullmq", "Queue") | ("bull", "default" | "Queue" | "") => Lib::Queue,
        ("ioredis", "default" | "Redis" | "Cluster" | "") | ("@upstash/redis", "Redis") => Lib::Redis,
        ("redis", "RedisClientType") => Lib::Redis,
        ("async-mutex", "Mutex" | "MutexInterface") => Lib::Mutex,
        ("async-mutex", "Semaphore") => Lib::Semaphore,
        ("redlock", "default" | "Redlock" | "") => Lib::Redlock,
        ("openai", "default" | "OpenAI" | "AzureOpenAI" | "") => Lib::OpenAi,
        ("@anthropic-ai/sdk", "default" | "Anthropic" | "") => Lib::Anthropic,
        ("@google/genai", "GoogleGenAI") => Lib::Gemini,
        ("ai", "ToolLoopAgent" | "Experimental_Agent") => Lib::ToolLoop,
        ("@openai/agents" | "@openai/agents-core", "Agent") => Lib::Agent,
        (_, "Client") if package.starts_with("@modelcontextprotocol/") => Lib::ToolClient,
        _ => return None,
    };
    Some(found)
}

/// The object that a call of a package's function gives.
pub fn call(package: &str, name: &str) -> Option<Lib> {
    let last = name.rsplit('.').next().unwrap_or(name);
    let found = match (package, last) {
        ("mysql2/promise", "createPool") => Lib::MysqlPool,
        ("mysql2/promise", "createConnection") => Lib::MysqlClient,
        ("nodemailer", "createTransport") => Lib::Nodemailer,
        ("twilio", "default" | "twilio" | "") => Lib::Twilio,
        ("stripe", "default" | "") => Lib::Stripe,
        ("redis", "createClient") => Lib::RedisClient,
        ("knex", "default" | "knex" | "") => Lib::Knex,
        ("@supabase/supabase-js", "createClient") | ("@supabase/ssr", "createServerClient") => Lib::Supabase,
        ("mongoose", "model") => Lib::MongooseModel,
        ("@sendgrid/mail", _) => return None,
        (_, "drizzle") if package.starts_with("drizzle-orm") => Lib::Drizzle,
        _ => return None,
    };
    Some(found)
}

/// The object that a method of a known object gives.
pub fn method(lib: Lib, name: &str) -> Option<Lib> {
    let found = match (lib, name) {
        (Lib::Prisma, "$extends") => Lib::Prisma,
        (Lib::PgPool, "connect") => Lib::PgConnection,
        (Lib::MysqlPool, "getConnection") => Lib::MysqlConnection,
        (Lib::TypeormSource, "createQueryRunner") => Lib::TypeormRunner,
        (Lib::TypeormSource | Lib::TypeormManager, "getRepository") => Lib::TypeormRepository,
        (Lib::TypeormRepository, "extend") => Lib::TypeormRepository,
        (Lib::MongoClient, "db") => Lib::MongoDb,
        (Lib::MongoDb, "collection") => Lib::MongoCollection,
        (Lib::Mutex | Lib::Semaphore, "acquire") => Lib::Release,
        (Lib::Redlock, "acquire" | "lock") => Lib::RedisLock,
        (Lib::Redis | Lib::RedisClient, "duplicate") => Lib::Redis,
        _ => return None,
    };
    Some(found)
}

/// The object that a property of a known object holds.
pub fn property(lib: Lib, name: &str) -> Option<Lib> {
    match (lib, name) {
        (Lib::TypeormSource | Lib::TypeormRunner | Lib::TypeormRepository, "manager") => Some(Lib::TypeormManager),
        (Lib::Mutex | Lib::Semaphore, "release") => Some(Lib::Release),
        _ => None,
    }
}

/// The object that a method hands to the function it is given.
pub fn lent(lib: Lib, method: &str) -> Option<Lib> {
    let found = match (lib, method) {
        (Lib::Prisma, "$transaction") => Lib::PrismaTx,
        (Lib::Drizzle | Lib::DrizzleTx, "transaction") => Lib::DrizzleTx,
        (Lib::TypeormSource | Lib::TypeormManager, "transaction") => Lib::TypeormManager,
        (Lib::Knex | Lib::KnexTx, "transaction") => Lib::KnexTx,
        _ => return None,
    };
    Some(found)
}
