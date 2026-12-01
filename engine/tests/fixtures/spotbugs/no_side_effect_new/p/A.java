package p;

import java.util.ArrayList;
import java.util.List;

public class A {
    int count;
    List<String> names = new ArrayList<>();

    static class Plain {}

    static class Buffered {
        final StringBuilder text = new StringBuilder();
    }

    void dropSourceClassWithListField() {
        if (count < 0) {
            return;
        }
        new A();
    }

    void dropSourceClasses() {
        new Plain();
        new Buffered();
    }

    void dropJdkClasses() {
        new ArrayList<String>();
        new StringBuilder();
    }
}
