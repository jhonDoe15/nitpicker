package lombok;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Retention(RetentionPolicy.SOURCE)
public @interface Locked {
    String value() default "";

    @interface Read {
        String value() default "";
    }

    @interface Write {
        String value() default "";
    }
}
