package org.springframework.dao;

public class DataAccessException extends RuntimeException {}

class IncorrectResultSizeDataAccessException extends DataAccessException {}

class EmptyResultDataAccessException extends IncorrectResultSizeDataAccessException {}
