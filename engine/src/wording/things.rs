use super::words;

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
const LINKING: &[&str] = &[
    "by", "with", "for", "from", "in", "of", "where", "and", "or", "if", "to", "when", "using",
];

pub fn singular(word: &str) -> String {
    if let Some(stem) = word.strip_suffix("ies").filter(|stem| stem.len() > 1) {
        return format!("{stem}y");
    }
    let is_plural = word.len() > 3 && word.ends_with('s') && !word.ends_with("ss") && !word.ends_with("us");
    word[..word.len() - usize::from(is_plural)].to_string()
}

pub fn things(name: &str) -> Vec<String> {
    let words = words(name);
    let said = words
        .iter()
        .enumerate()
        .take_while(|(at, word)| *at == 0 || !LINKING.contains(&word.as_str()));
    said.map(|(_, word)| word)
        .filter(|word| word.len() > 2 && !NOT_A_THING.contains(&format!(" {word} ")))
        .map(|word| singular(word))
        .collect()
}

pub fn names_transaction(name: &str) -> bool {
    let words = words(name);
    let at = words
        .iter()
        .position(|word| ["transaction", "tx"].contains(&word.as_str()));
    at.is_some_and(|at| at > 0 && !LINKING.contains(&words[at - 1].as_str()))
}

pub fn table(sql: &str) -> Option<String> {
    let mut words = sql
        .split(|found: char| found.is_whitespace() || "`\"'()".contains(found))
        .filter(|word| !word.is_empty());
    while let Some(word) = words.next() {
        if ["FROM", "INTO", "UPDATE", "TABLE"].contains(&word.to_ascii_uppercase().as_str()) {
            return things(words.next()?.rsplit('.').next()?).pop();
        }
    }
    None
}

pub fn of_path(path: &str) -> Option<String> {
    let path = path.split('?').next().unwrap_or_default();
    path.split(['/', ':', ' '])
        .filter_map(|part| things(part).pop())
        .next_back()
}
