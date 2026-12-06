package demo;

import java.util.List;

public class App {
    private int x;
    private volatile int v;

    @SuppressWarnings("PMD.NoPrintln")
    void quiet() {
        System.out.println("quiet");
    }

    @SuppressWarnings("PMD.NoPrintln")
    void noisy() {
        int y = 1;
    }

    void run(List<String> names) {
        names.forEach(name -> System.out.println(name));
        if (x > 0) x++;
        System.out.println(x); // NOPMD
        System.out.println(v); // NITPICKER-NO-INLINE-SUPPRESSION
    }

    void helper() {
        System.out.println("helper");
    }
}
