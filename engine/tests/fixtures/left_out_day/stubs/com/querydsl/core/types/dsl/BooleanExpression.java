package com.querydsl.core.types.dsl;

import com.querydsl.core.types.Predicate;

public class BooleanExpression implements Predicate {
    public BooleanExpression and(BooleanExpression other) {
        return this;
    }

    public BooleanExpression or(Predicate other) {
        return this;
    }

    @Override
    public BooleanExpression not() {
        return this;
    }
}
