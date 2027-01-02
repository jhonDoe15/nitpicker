package v;

import java.util.List;

class RawResult {
    static class Base {
        List<String> names() {
            return null;
        }
    }

    static class Child extends Base {
        @Override
        List names() {
            return null;
        }
    }
}
