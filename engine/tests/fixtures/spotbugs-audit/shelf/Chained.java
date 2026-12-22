package shelf;

class Chained {
    Chained then(Object step) {
        return this;
    }

    void run(Chained start) {
        start.then(new Object() {
            int first;
        }).then(new Object() {
            int second;
        }).then(new Object() {
            int third;
        });
    }
}
