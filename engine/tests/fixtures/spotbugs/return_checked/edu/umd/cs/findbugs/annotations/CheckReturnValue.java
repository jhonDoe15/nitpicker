package edu.umd.cs.findbugs.annotations;

public @interface CheckReturnValue {
    Priority priority() default Priority.MEDIUM;
}
