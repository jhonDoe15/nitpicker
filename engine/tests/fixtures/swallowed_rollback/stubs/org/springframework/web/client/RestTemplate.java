package org.springframework.web.client;

import java.net.URI;

public class RestTemplate implements RestOperations {
    @Override
    public URI postForLocation(String url, Object request, Object... variables) {
        return null;
    }
}
