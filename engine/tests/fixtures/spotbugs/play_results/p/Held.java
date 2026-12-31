package p;

import play.api.mvc.Result;

public class Held {
    Object plain(Result result) {
        String type = "text/plain";
        return result.as(type);
    }

    Object either(Result result, boolean first) {
        return result.as(first ? "text/html" : "text/plain");
    }

    Object html(Result result) {
        String type = "text/html";
        return result.as(type);
    }

    Object given(Result result, String type) {
        return result.as(type);
    }
}
