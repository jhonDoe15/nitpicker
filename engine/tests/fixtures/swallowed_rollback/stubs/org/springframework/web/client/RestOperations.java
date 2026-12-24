package org.springframework.web.client;

import java.net.URI;

public interface RestOperations {
    URI postForLocation(String url, Object request, Object... variables);
}
