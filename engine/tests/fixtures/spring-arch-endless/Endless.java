package shop.endless;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import org.springframework.boot.autoconfigure.SpringBootApplication;
import org.springframework.stereotype.Service;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;

@SpringBootApplication
class App {}

@RestController
class Trees {
    @PostMapping
    void concrete(@RequestBody Tree<String> tree) {}

    @PostMapping
    void generic(@RequestBody Node<String> node) {}

    @PostMapping
    void open(@RequestBody Leaf<Object> leaf) {}

    @PostMapping
    void list(@RequestBody Holder holder) {}
}

class Tree<T> {
    public Tree<String> left;
    public Tree<Integer> right;
    public T value;
}

class Node<T> {
    public Node<T> left;
    public Node<T> right;
    public T value;
}

class Leaf<T> {
    public Leaf<T> next;
    public T value;
}

class Nodes extends ArrayList<Nodes> implements List<Nodes>, Collection<Nodes>, Iterable<Nodes> {}

class Holder {
    public Nodes nodes;
}

class C0 {
    void reach() {}
}

class C1 extends C0 {
    void step1x0() {
        reach();
    }
    void step1x1() {
        reach();
    }
    void step1x2() {
        reach();
    }
    void step1x3() {
        reach();
    }
    void step1x4() {
        reach();
    }
}

class C2 extends C1 {
    void step2x0() {
        reach();
    }
    void step2x1() {
        reach();
    }
    void step2x2() {
        reach();
    }
    void step2x3() {
        reach();
    }
    void step2x4() {
        reach();
    }
}

class C3 extends C2 {
    void step3x0() {
        reach();
    }
    void step3x1() {
        reach();
    }
    void step3x2() {
        reach();
    }
    void step3x3() {
        reach();
    }
    void step3x4() {
        reach();
    }
}

class C4 extends C3 {
    void step4x0() {
        reach();
    }
    void step4x1() {
        reach();
    }
    void step4x2() {
        reach();
    }
    void step4x3() {
        reach();
    }
    void step4x4() {
        reach();
    }
}

class C5 extends C4 {
    void step5x0() {
        reach();
    }
    void step5x1() {
        reach();
    }
    void step5x2() {
        reach();
    }
    void step5x3() {
        reach();
    }
    void step5x4() {
        reach();
    }
}

class C6 extends C5 {
    void step6x0() {
        reach();
    }
    void step6x1() {
        reach();
    }
    void step6x2() {
        reach();
    }
    void step6x3() {
        reach();
    }
    void step6x4() {
        reach();
    }
}

class C7 extends C6 {
    void step7x0() {
        reach();
    }
    void step7x1() {
        reach();
    }
    void step7x2() {
        reach();
    }
    void step7x3() {
        reach();
    }
    void step7x4() {
        reach();
    }
}

class C8 extends C7 {
    void step8x0() {
        reach();
    }
    void step8x1() {
        reach();
    }
    void step8x2() {
        reach();
    }
    void step8x3() {
        reach();
    }
    void step8x4() {
        reach();
    }
}

class C9 extends C8 {
    void step9x0() {
        reach();
    }
    void step9x1() {
        reach();
    }
    void step9x2() {
        reach();
    }
    void step9x3() {
        reach();
    }
    void step9x4() {
        reach();
    }
}

@Service
class C10 extends C9 {
    void step10x0() {
        reach();
    }
    void step10x1() {
        reach();
    }
    void step10x2() {
        reach();
    }
    void step10x3() {
        reach();
    }
    void step10x4() {
        reach();
    }
}
