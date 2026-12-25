package com.querydsl.jpa.impl;

import com.querydsl.core.types.Predicate;
import java.util.List;

public class JPAQuery<T> {
    public JPAQuery<T> where(Predicate... conditions) {
        return this;
    }

    public List<T> fetch() {
        return List.of();
    }
}
