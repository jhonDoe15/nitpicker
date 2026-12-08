package lib2.gone;
import java.lang.annotation.*;
@Retention(RetentionPolicy.CLASS) @Target({ElementType.METHOD, ElementType.FIELD})
public @interface NonNull {}
