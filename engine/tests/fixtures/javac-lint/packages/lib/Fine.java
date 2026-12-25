package lib;
public @interface Fine { int value() default 0; @Deprecated int old() default 0; Class<?> type() default Object.class; }
