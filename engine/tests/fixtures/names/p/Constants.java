package p;

enum Constants {
    A(new Object() instanceof String s ? s.length() : 0),
    B(new Object() instanceof String s ? 1 : s.length());

    Constants(int size) {}
}
