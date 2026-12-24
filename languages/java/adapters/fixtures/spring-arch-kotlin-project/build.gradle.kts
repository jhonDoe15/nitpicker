plugins {
    kotlin("jvm") version "2.4.21"
}

repositories {
    mavenCentral()
}

dependencies {
    compileOnly("org.springframework:spring-context:6.2.19")
    compileOnly("org.springframework:spring-web:6.2.19")
    compileOnly("org.springframework:spring-messaging:6.2.19")
    compileOnly("com.fasterxml.jackson.core:jackson-databind:2.21.7")
    compileOnly("org.springframework:spring-jdbc:6.2.19")
    compileOnly("org.springframework.data:spring-data-jpa:3.5.13")
    compileOnly("org.springframework.boot:spring-boot:3.5.16")
    compileOnly("org.springframework.boot:spring-boot-autoconfigure:3.5.16")
    compileOnly("jakarta.persistence:jakarta.persistence-api:3.1.0")
    compileOnly("org.springframework:spring-webflux:6.2.19")
    compileOnly("jakarta.ws.rs:jakarta.ws.rs-api:3.1.0")
    compileOnly("io.micronaut:micronaut-http:4.9.9")
    compileOnly("io.vertx:vertx-web:4.5.21")
    compileOnly("org.jmolecules:jmolecules-ddd:2.0.1")
    testCompileOnly("org.springframework:spring-test:6.2.19")
    testCompileOnly("org.springframework.boot:spring-boot-test:3.5.16")
    testCompileOnly("org.springframework.boot:spring-boot-test-autoconfigure:3.5.16")
}
