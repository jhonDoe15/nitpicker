package made;
class Aaaa {
    public void Aaaa() {
        System.out.println();
    }
}
class Bbbb {
    public void Bbbb(int i) {
        System.out.println();
    }
}
class Cccc {
    public void Cccc(int i) {
        System.out.println();
    }
    Cccc(int i) {
    }
}
class Dddd {
    public void Dddd(int i) {
        System.out.println();
    }
    Dddd() {
    }
    Dddd(String s) {
    }
}
class Eeee {
    public Eeee Eeee(int i) {
        return this;
    }
}
class Ffff {
    public void Ffff() {
        System.out.println();
    }
    Ffff(int i) {
    }
}
class Gggg {
    void Gggg() {
        System.out.println();
    }
    Gggg() {
    }
}
class Hhhh {
    static void Hhhh() {
        System.out.println();
    }
}
class Iiii {
    @Deprecated void Iiii() {
        System.out.println();
    }
}
class Jjjj {
    void Jjjj() {
    }
    Jjjj(int i) {
    }
    class In {
        void In() {
        }
    }
    class On {
        void On() {
            System.out.println();
        }
    }
    static class Un {
        void Un() {
        }
    }
    private class Ln {
        private void Ln() {
        }
    }
}
class Kkkk {
    @Deprecated void Kkkk() {
        System.out.println();
    }
    Kkkk(int i) {
    }
}
class Llll {
    static void Llll() {
        System.out.println();
    }
    Llll(int i) {
    }
}
enum Mmmm {
    A;
    void Mmmm() {
        System.out.println();
    }
}
record Nnnn(int i) {
    void Nnnn() {
        System.out.println();
    }
}
abstract class Oooo {
    abstract void Oooo();
    Oooo(int i) {
    }
}
class Pppp {
    final int n;
    void Pppp() {
        throw new UnsupportedOperationException();
    }
    Pppp(int i) {
        n = i;
    }
    int Pppp(int i) {
        return n;
    }
}
class Qqqq {
    class In {
        void In() {
        }
        int z() {
            return Qqqq.this.hashCode();
        }
    }
}
