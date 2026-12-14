package loops;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.List;
import org.junit.jupiter.api.Test;

class LiteralLoopTest {
    @Test
    void allSchemesAccepted() {
        String[] uris = { "http://a/b", "https://a/b", "ftp://a/b" };
        for (String uri : uris) {
            assertEquals(uri, Links.normalize(uri));
        }
    }

    @Test
    void allocatedArray() {
        int[] sizes = new int[] { 1, 2, 3 };
        for (int size : sizes) {
            assertEquals(size, Links.size(size));
        }
    }

    @Test
    void listOfNames() {
        List<String> names = List.of("a", "b");
        for (String name : names) {
            assertEquals(name, Links.normalize(name));
        }
    }

    @Test
    void loadedArray() {
        String[] uris = Links.load();
        for (String uri : uris) {
            assertEquals(uri, Links.normalize(uri));
        }
    }

    @Test
    void reassignedArray() {
        String[] uris = { "http://a/b" };
        uris = Links.load();
        for (String uri : uris) {
            assertEquals(uri, Links.normalize(uri));
        }
    }

    @Test
    void emptyArray() {
        String[] uris = {};
        for (String uri : uris) {
            assertEquals(uri, Links.normalize(uri));
        }
    }
}
