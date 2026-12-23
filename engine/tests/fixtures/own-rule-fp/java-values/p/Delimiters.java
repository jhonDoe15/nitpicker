package p;

import org.springframework.beans.factory.annotation.Value;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;

class Delimiters {
    static class CsvProperties {
        String getDelimiter() {
            return ".";
        }
    }

    static class Line {
        String getDelimiter() {
            return ".";
        }
    }

    private final CsvProperties props = new CsvProperties();
    @Value("${csv.separator}")
    private String separator;

    void configured(String line, CsvProperties passed) {
        line.split(props.getDelimiter()); // hint
        line.split(passed.getDelimiter()); // hint
        line.split(this.separator); // hint
    }

    @Value("${csv.escape}")
    private String escape;

    void bound(String line, @RequestBody CsvProperties body) {
        line.split(body.getDelimiter()); // reported
    }

    @PostMapping
    void mapped(String line, CsvProperties form) {
        line.split(form.getDelimiter()); // reported
    }

    void overwritten(String line, String value) {
        escape = value;
        line.split(escape); // reported
    }

    void runtime(String line, String separator, Line request) {
        line.split(separator); // reported
        line.split(request.getDelimiter()); // reported
        line.replaceAll(props.getDelimiter(), ""); // reported
    }
}
