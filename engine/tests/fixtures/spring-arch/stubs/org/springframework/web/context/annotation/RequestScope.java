package org.springframework.web.context.annotation;

import java.lang.annotation.*;
import org.springframework.context.annotation.Scope;
import org.springframework.context.annotation.ScopedProxyMode;

@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.TYPE, ElementType.METHOD})
@Scope("request")
public @interface RequestScope {
  ScopedProxyMode proxyMode() default ScopedProxyMode.TARGET_CLASS;
}
