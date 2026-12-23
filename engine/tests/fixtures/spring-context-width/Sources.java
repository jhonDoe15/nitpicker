package shop;

import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.stereotype.Component;
import org.springframework.stereotype.Repository;
import org.springframework.test.context.bean.override.mockito.MockitoBean;

interface Prices {
}

@Repository
class StoredPrices implements Prices {
}

interface Format {
}

@Component
class PlainFormat implements Format {
}

@Component
class Cart {
    Cart(Prices prices, Format format) {
    }
}

@Component
class Greeting {
    @Value("${greeting}")
    String text;
}

@Component
class Receipts {
    Receipts(StringBuilder library) {
    }
}

@SpringBootTest
class MockedCartTest {
    @Autowired
    Cart cart;
    @MockitoBean
    Prices prices;

    @Test
    void totals() {
        cart.hashCode();
    }
}

@SpringBootTest
class StoredCartTest {
    @Autowired
    Cart cart;

    @Test
    void totals() {
        cart.hashCode();
    }
}

@SpringBootTest
class PropertyTest {
    @Autowired
    Greeting greeting;

    @Test
    void greets() {
        greeting.hashCode();
    }
}

@SpringBootTest
class LibraryDependencyTest {
    @Autowired
    Receipts receipts;

    @Test
    void prints() {
        receipts.hashCode();
    }
}

@SpringBootTest
class ContextLoadsTest {
    @Autowired
    PlainFormat format;

    @Test
    void contextLoads() {
    }
}

@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
class ServerTest {
    @Autowired
    PlainFormat format;

    @Test
    void serves() {
        format.hashCode();
    }
}

@SpringBootTest(classes = PlainFormat.class)
class NarrowedTest {
    @Autowired
    PlainFormat format;

    @Test
    void formats() {
        format.hashCode();
    }
}
