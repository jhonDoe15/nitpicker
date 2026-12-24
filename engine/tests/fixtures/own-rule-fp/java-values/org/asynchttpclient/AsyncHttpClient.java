package org.asynchttpclient;

import java.util.concurrent.Future;

public interface AsyncHttpClient {
    Request prepareGet(String url);

    interface Request {
        Request setRequestTimeout(int millis);

        Future<Object> execute();
    }
}
