//! Packages that a file which puts an application together often imports, none of which sets up validation.

const HARMLESS_SCOPES: [&str; 10] = [
    "@nestjs/",
    "@nestjs-modules/",
    "@golevelup/",
    "@sentry/",
    "@willsoto/",
    "@nestjsx/",
    "@fastify/",
    "@opentelemetry/",
    "@prisma/",
    "@vendia/",
];
/// Packages that a file which starts an application often imports, none of which sets up validation.
const HARMLESS: [&str; 44] = [
    "aws-lambda",
    "aws-serverless-express",
    "body-parser",
    "class-transformer",
    "class-validator",
    "cluster",
    "compression",
    "config",
    "connect-redis",
    "cookie-parser",
    "cookie-session",
    "cors",
    "crypto",
    "csurf",
    "dotenv",
    "dotenv-expand",
    "events",
    "express",
    "express-basic-auth",
    "express-rate-limit",
    "express-session",
    "fastify",
    "fs",
    "helmet",
    "http",
    "https",
    "ioredis",
    "lodash",
    "module-alias",
    "moment",
    "morgan",
    "os",
    "passport",
    "path",
    "pino",
    "process",
    "redis",
    "reflect-metadata",
    "rxjs",
    "serverless-http",
    "source-map-support",
    "typeorm",
    "url",
    "winston",
];

/// The package is NestJS's own, one of its public companions, or a common one that has nothing to do with validation.
pub fn is_harmless(package: &str) -> bool {
    let name = package.split('/').next().unwrap_or(package);
    package.starts_with("node:")
        || HARMLESS_SCOPES.iter().any(|scope| package.starts_with(scope))
        || name.starts_with("nestjs-")
        || name.starts_with("nest-")
        || HARMLESS.contains(&name)
}
