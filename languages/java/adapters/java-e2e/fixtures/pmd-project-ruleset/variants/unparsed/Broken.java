package demo;

class Broken {
    void count() {
        \u0076ar limit = 2;
        for (int i = 0; i < limit; i++) {
            System.out.println(i);
        }
    }
}
