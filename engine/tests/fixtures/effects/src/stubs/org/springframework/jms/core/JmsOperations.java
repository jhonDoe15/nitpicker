package org.springframework.jms.core;

public interface JmsOperations {
    void convertAndSend(String destination, Object message);
}
