package shop;

import feign.RequestLine;

public interface PriceClient {
    @RequestLine("GET /price/{id}")
    int price(long id);

    int cached(long id);
}
