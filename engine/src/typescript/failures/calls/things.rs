//! Which thing a call names: `customer` for `db.customer.create`, `createCustomer` and
//! `insert({ table: 'customers' })`.
use crate::typescript::support::words::words;

/// Words that say how a call works, or that fit anything.
const NOT_A_THING: &str = " \
    db database prisma drizzle knex supabase mongo client this self service api axios http https fetch request store \
    storage repository repo dao manager model models dal data tx trx transaction handler helper new get find list \
    load read query select search count look lookup has is was are exists exist check retrieve scan all first one \
    many unique throw by id ids for with from and or the of in on to at up delete remove revoke cancel disable \
    deactivate stop terminate destroy detach kill unlink invalidate expire block purge create insert register add \
    send charge post set put save write upsert replace update patch persist notify mark publish enqueue accept \
    complete finish close existing already current latest last next previous async safe maybe try row rows record \
    records entity entities sent delivered notified done created registered added found command execute exec run raw \
    prepare sql server internal external my own ";
/// Words after which a name says how, not what.
const LINKING: &[&str] = &["by", "with", "for", "from", "in", "of", "where", "and", "or", "if", "to", "when", "using"];

fn single(word: &str) -> String {
    if let Some(stem) = word.strip_suffix("ies").filter(|stem| stem.len() > 1) {
        return format!("{stem}y");
    }
    let is_plural = word.len() > 3 && word.ends_with('s') && !word.ends_with("ss") && !word.ends_with("us");
    word[..word.len() - usize::from(is_plural)].to_string()
}

/// The words of a name that stand for a thing, in the order they are written.
pub fn things(name: &str) -> Vec<String> {
    let words = words(name);
    let said = words.iter().enumerate().take_while(|(at, word)| *at == 0 || !LINKING.contains(&word.as_str()));
    said.map(|(_, word)| word)
        .filter(|word| word.len() > 2 && !NOT_A_THING.contains(&format!(" {word} ")))
        .map(|word| single(word))
        .collect()
}

/// The call makes or sends a transaction, unlike `createInTransaction`, which works in one.
pub fn names_transaction(name: &str) -> bool {
    let words = words(name);
    let at = words.iter().position(|word| ["transaction", "tx"].contains(&word.as_str()));
    at.is_some_and(|at| at > 0 && !LINKING.contains(&words[at - 1].as_str()))
}

/// The table that a statement in SQL reads or changes.
pub fn table(sql: &str) -> Option<String> {
    let mut words =
        sql.split(|found: char| found.is_whitespace() || "`\"'()".contains(found)).filter(|word| !word.is_empty());
    while let Some(word) = words.next() {
        if ["FROM", "INTO", "UPDATE", "TABLE"].contains(&word.to_ascii_uppercase().as_str()) {
            return things(words.next()?.rsplit('.').next()?).pop();
        }
    }
    None
}

/// The last named part of a path: `hook` for `/api/v1/hooks/`.
pub fn of_path(path: &str) -> Option<String> {
    let path = path.split('?').next().unwrap_or_default();
    path.split(['/', ':', ' ']).filter_map(|part| things(part).pop()).next_back()
}
