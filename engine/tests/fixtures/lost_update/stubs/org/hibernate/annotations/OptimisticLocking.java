package org.hibernate.annotations;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Retention(RetentionPolicy.RUNTIME)
public @interface OptimisticLocking {
    OptimisticLockType type() default OptimisticLockType.VERSION;
}
