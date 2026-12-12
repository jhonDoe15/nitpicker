package shapes;

import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

public final class Marks {
    private Marks() {}

    public enum Level { LOW, HIGH }

    @Retention(RetentionPolicy.RUNTIME)
    public @interface Seen {
        byte b() default 1;
        boolean z() default true;
        char c() default 'x';
        short s() default 2;
        int i() default 3;
        long j() default 4L;
        float f() default 1.5f;
        double d() default 2.5;
        String text() default "café 😀";
        Class<?> type() default int[].class;
        Level level() default Level.LOW;
        Hidden nested() default @Hidden(names = {"a", "b"});
        int[] numbers() default {1, 2};
        boolean[] flags() default {};
        Level[] levels() default {Level.HIGH, Level.LOW};
        Class<?>[] types() default {String.class, void.class};
    }

    @Retention(RetentionPolicy.CLASS)
    public @interface Hidden {
        String[] names() default {};
    }

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    public @interface Checked {}

    @Retention(RetentionPolicy.CLASS)
    @Target(ElementType.TYPE_USE)
    public @interface Quiet {}
}
