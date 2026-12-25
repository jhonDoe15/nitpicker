package com.querydsl.core;

import com.querydsl.core.types.Predicate;

public class BooleanBuilder implements Predicate {
    public BooleanBuilder and(Predicate other) {
        return this;
    }

    public BooleanBuilder or(Predicate other) {
        return this;
    }

    @Override
    public BooleanBuilder not() {
        return this;
    }
}
