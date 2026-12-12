package org.springframework.context.annotation;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE)
public @interface ComponentScan {
  String[] value() default {};

  ScopedProxyMode scopedProxy() default ScopedProxyMode.DEFAULT;
}
