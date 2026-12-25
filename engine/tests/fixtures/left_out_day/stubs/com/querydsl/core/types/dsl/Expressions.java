package com.querydsl.core.types.dsl;

public class Expressions {
    public static BooleanExpression allOf(BooleanExpression... parts) {
        return parts[0];
    }

    public static BooleanExpression anyOf(BooleanExpression... parts) {
        return parts[0];
    }
}
