package org.springframework.dao;

public abstract class DataAccessException extends RuntimeException {
    public DataAccessException(String message) {
        super(message);
    }
}
