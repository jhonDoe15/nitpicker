package com.fasterxml.jackson.annotation;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.TYPE, ElementType.METHOD, ElementType.FIELD})
public @interface JsonIgnoreProperties {
  String[] value() default {};
}
