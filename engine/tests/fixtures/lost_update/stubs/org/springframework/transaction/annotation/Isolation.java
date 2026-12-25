package org.springframework.transaction.annotation;

public enum Isolation {
    DEFAULT,
    READ_COMMITTED,
    REPEATABLE_READ,
    SERIALIZABLE
}
