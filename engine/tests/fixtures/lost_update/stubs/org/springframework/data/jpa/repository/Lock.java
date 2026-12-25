package org.springframework.data.jpa.repository;

import jakarta.persistence.LockModeType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Retention(RetentionPolicy.RUNTIME)
public @interface Lock {
    LockModeType value();
}
