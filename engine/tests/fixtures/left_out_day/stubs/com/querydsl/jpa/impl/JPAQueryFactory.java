package com.querydsl.jpa.impl;

import com.querydsl.core.types.dsl.EntityPathBase;

public class JPAQueryFactory {
    public <T> JPAQuery<T> selectFrom(EntityPathBase<T> entity) {
        return new JPAQuery<>();
    }
}
