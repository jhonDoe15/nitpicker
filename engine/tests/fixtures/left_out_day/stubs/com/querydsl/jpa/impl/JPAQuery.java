package com.querydsl.jpa.impl;

import com.querydsl.core.types.dsl.BooleanExpression;
import java.util.List;

public class JPAQuery<T> {
    public JPAQuery<T> where(BooleanExpression... conditions) {
        return this;
    }

    public List<T> fetch() {
        return List.of();
    }
}
