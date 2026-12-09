package com.fasterxml.jackson.annotation;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.METHOD, ElementType.FIELD, ElementType.PARAMETER})
public @interface JsonProperty {
  String value() default "";

  Access access() default Access.AUTO;

  enum Access {
    AUTO,
    READ_ONLY,
    WRITE_ONLY
  }
}
