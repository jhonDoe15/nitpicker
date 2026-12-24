package org.springframework.jdbc.core.namedparam;

public class MapSqlParameterSource implements SqlParameterSource {
    public MapSqlParameterSource() {
    }

    public MapSqlParameterSource(String name, Object value) {
    }

    public MapSqlParameterSource addValue(String name, Object value) {
        return this;
    }
}
