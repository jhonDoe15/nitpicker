plugins {
    kotlin("jvm") version "2.4.21"
    kotlin("plugin.spring") version "2.4.21"
    kotlin("plugin.jpa") version "2.4.21"
}

allOpen {
    annotation("jakarta.persistence.Entity")
    annotation("jakarta.persistence.MappedSuperclass")
    annotation("jakarta.persistence.Embeddable")
}

repositories {
    mavenCentral()
}

dependencies {
    compileOnly("org.springframework:spring-context:6.2.19")
    compileOnly("org.springframework:spring-tx:6.2.19")
    compileOnly("org.springframework:spring-web:6.2.19")
    compileOnly("org.springframework:spring-webflux:6.2.19")
    compileOnly("org.springframework:spring-webmvc:6.2.19")
    compileOnly("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
    compileOnly("org.springframework:spring-jdbc:6.2.19")
    compileOnly("org.jooq:jooq:3.19.39")
    compileOnly("org.springframework.data:spring-data-jpa:3.5.13")
    compileOnly("org.springframework.boot:spring-boot:3.5.16")
    compileOnly("org.springframework.boot:spring-boot-autoconfigure:3.5.16")
    compileOnly("org.springframework.security:spring-security-config:6.5.11")
    compileOnly("org.springframework.security:spring-security-web:6.5.11")
    compileOnly("org.springframework.security:spring-security-core:6.5.11")
    compileOnly("org.springframework.security:spring-security-crypto:6.5.11")
    compileOnly("com.fasterxml.jackson.core:jackson-databind:2.21.7")
    compileOnly("jakarta.annotation:jakarta.annotation-api:2.1.1")
    compileOnly("jakarta.servlet:jakarta.servlet-api:6.0.0")
    compileOnly("jakarta.persistence:jakarta.persistence-api:3.1.0")
    compileOnly("jakarta.validation:jakarta.validation-api:3.0.2")
    compileOnly("jakarta.transaction:jakarta.transaction-api:2.0.1")
    compileOnly("org.slf4j:slf4j-api:2.0.17")
    compileOnly("io.netty:netty-transport:4.1.124.Final")
    compileOnly("org.apache.kafka:kafka-clients:4.2.2")
    compileOnly("io.github.resilience4j:resilience4j-annotations:2.2.0")
    compileOnly("io.micrometer:micrometer-core:1.15.12")
    compileOnly("org.aspectj:aspectjrt:1.9.24")
    compileOnly("com.github.ben-manes.caffeine:caffeine:3.2.2")
}
