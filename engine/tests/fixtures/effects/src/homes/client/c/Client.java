package c;

import org.springframework.web.client.RestOperations;

public class Client implements RestOperations {
    @Override
    public <T> T getForObject(String url, Class<T> type) {
        return null;
    }
}
