package shop;

import com.fasterxml.jackson.databind.ObjectMapper;

public class Child extends Base {
    Child(ObjectMapper json) {
        super(json);
    }

    Object parse(String text) throws Exception {
        return new ObjectMapper().readTree(text);
    }
}
