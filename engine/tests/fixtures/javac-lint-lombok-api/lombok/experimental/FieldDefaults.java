package lombok.experimental;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import lombok.AccessLevel;

@Retention(RetentionPolicy.SOURCE)
public @interface FieldDefaults {
    AccessLevel level() default AccessLevel.NONE;

    boolean makeFinal() default false;
}
