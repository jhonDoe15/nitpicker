package org.junit.jupiter.api.extension;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.TYPE, ElementType.METHOD, ElementType.FIELD, ElementType.ANNOTATION_TYPE})
@Inherited
@Repeatable(Extensions.class)
public @interface ExtendWith {
  Class<? extends Extension>[] value();
}
