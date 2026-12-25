package com.querydsl.core.types.dsl;

public class EntityPathBase<T> {
    protected <A> DateTimePath<A> createDateTime(String name, Class<A> type) {
        return new DateTimePath<>(name);
    }
}
