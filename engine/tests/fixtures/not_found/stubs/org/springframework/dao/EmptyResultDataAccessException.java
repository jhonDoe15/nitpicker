package org.springframework.dao;

public class EmptyResultDataAccessException extends DataAccessException {
    public EmptyResultDataAccessException(int expected) {
        super("expected " + expected);
    }
}
