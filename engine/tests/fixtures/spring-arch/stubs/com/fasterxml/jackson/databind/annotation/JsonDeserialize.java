package com.fasterxml.jackson.databind.annotation;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.METHOD, ElementType.FIELD, ElementType.TYPE})
public @interface JsonDeserialize {
  Class<?> as() default Void.class;
}
