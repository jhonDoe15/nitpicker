package com.fasterxml.jackson.annotation;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
public @interface JsonTypeInfo {
    Id use();
    As include() default As.PROPERTY;
    String property() default "";
    Class<?> defaultImpl() default Object.class;
    enum Id { NONE, CLASS, MINIMAL_CLASS, NAME, CUSTOM }
    enum As { PROPERTY }
}
