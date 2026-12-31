package org.example.beans;

import java.util.List;

class Spread<T> {
    void setA(String... a) {}

    String[] getA() { return null; }

    void setB(int[]... b) {}

    int[][] getB() { return null; }

    void setC(List<?>... c) {}

    List<?>[] getC() { return null; }

    void setD(T... d) {}

    T[] getD() { return null; }

    void setE(String... e) {}

    int[] getE() { return null; }
}

class Wildcards {
    private List<? extends Number> c;

    List<Number> getC() { return null; }

    void setC(List<? extends Number> c) {}

    List<? extends Number> getA() { return null; }

    void setA(List<Number> a) {}

    List<? super Integer> getB() { return null; }

    void setB(List<Integer> b) {}

    Class<?> getF() { return null; }

    void setF(Class<? extends Object> f) {}

    List<? extends Number> getG() { return null; }

    void setG(List<? extends Number> g) {}
}

class Variables<T extends Comparable<T>> {
    T getA() { return null; }

    <T extends Comparable<T>> void setA(T a) {}

    <V> V getW() { return null; }

    <V> void setW(V w) {}

    List<T> getB() { return null; }

    void setB(List<T> b) {}
}

class Letters {
    private int ßa;
}
