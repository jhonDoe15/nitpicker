package com.querydsl.core.types.dsl;

public class DateTimePath<T> {
    private final String name;

    public DateTimePath(String name) {
        this.name = name;
    }

    public BooleanExpression between(T low, T high) {
        return null;
    }

    public BooleanExpression goe(T low) {
        return null;
    }

    public BooleanExpression loe(T high) {
        return null;
    }

    public BooleanExpression lt(T high) {
        return null;
    }

    @Override
    public String toString() {
        return name;
    }
}
