use super::Level;

const KEYS: &[&str] = &[
    "transactionIsolation",
    "TransactionIsolation",
    "hibernate.connection.isolation",
];
const ADVICE: &[&str] = &["<tx:advice", "TransactionInterceptor", "TransactionProxyFactoryBean"];

pub fn advised(text: &str) -> bool {
    ADVICE.iter().any(|mark| text.contains(mark))
}

fn written(after: &str) -> Level {
    let end = ["/>", "</"]
        .iter()
        .filter_map(|end| after.find(end))
        .min()
        .unwrap_or(after.len());
    let parts = after[..end].split(['"', '\'', '>', '<']).map(str::trim);
    let value = parts
        .map(|part| part.strip_prefix("Name").unwrap_or(part))
        .find(|part| !part.is_empty() && !part.ends_with('=') && *part != "value");
    value.map_or(Level::Unknown, Level::written)
}

pub fn levels(text: &str) -> Vec<Level> {
    let places = KEYS
        .iter()
        .flat_map(|key| text.match_indices(key).map(|(at, key)| at + key.len()));
    places.map(|after| written(&text[after..])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_of_a_pool_in_xml() {
        let known = [
            (
                r#"<property name="transactionIsolation" value="TRANSACTION_SERIALIZABLE"/>"#,
                Level::Serializable,
            ),
            (
                r#"<property name="defaultTransactionIsolation" value="8"/>"#,
                Level::Serializable,
            ),
            (
                r#"<bean p:transactionIsolation="TRANSACTION_READ_COMMITTED" p:poolName="shop"/>"#,
                Level::ReadCommitted,
            ),
            (
                "<property name=\"transactionIsolationName\">\n<value>TRANSACTION_REPEATABLE_READ</value>",
                Level::RepeatableRead,
            ),
            (
                r#"<property name="hibernate.connection.isolation">2</property>"#,
                Level::ReadCommitted,
            ),
            (
                r#"<property name="transactionIsolation" value="${db.isolation}"/>"#,
                Level::Unknown,
            ),
            (r#"<property name="transactionIsolation""#, Level::Unknown),
        ];
        known
            .iter()
            .for_each(|(text, expected)| assert_eq!(levels(text), [*expected], "{text}"));
        assert_eq!(levels(r#"<property name="url" value="jdbc:mysql://db/shop"/>"#), []);
    }
}
