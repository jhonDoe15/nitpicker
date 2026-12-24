package org.springframework.web.client;

public class RestTemplate implements RestOperations {
    @Override
    public native <T> T getForObject(String url, Class<T> type);
}
