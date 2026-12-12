package p;

class Unsure {
    void f(boolean b, String s, int i) {
        Object mixed = (Object) (b ? s : 1);
        String chosen = (String) switch (i) { case 1 -> s; default -> "z"; };
    }
}
