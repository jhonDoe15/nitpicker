package p;

public class Re {
    static class A1 {
        public boolean equals(Object o) {
            Object x = o;
            x = 1;
            return x instanceof String;
        }
    }

    static class A2 {
        public boolean equals(Object o) {
            Object x = o;
            {
                x = 2;
            }
            return x instanceof String;
        }
    }

    static class A3 {
        public boolean equals(A3 g) {
            return g instanceof Object;
        }
    }

    static class A4 {
        public boolean equals(Object o) {
            Object x = o == null ? new Object() : o;
            return x instanceof String;
        }
    }
}
