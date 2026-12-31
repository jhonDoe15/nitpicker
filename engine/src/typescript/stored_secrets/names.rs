//! Which column names hold a secret of the person the record belongs to.

const ALWAYS: &[&str] = &[
    "passwordhash",
    "hashedpassword",
    "passworddigest",
    "passwordsalt",
    "encryptedpassword",
    "pwdhash",
    "resettoken",
    "resettokenhash",
    "hashedresettoken",
    "resetpasswordtoken",
    "passwordresettoken",
    "forgotpasswordtoken",
    "confirmationtoken",
    "confirmtoken",
    "emailconfirmationtoken",
    "emailverificationtoken",
    "verificationtoken",
    "verifytoken",
    "activationtoken",
    "twofactorsecret",
    "twofasecret",
    "totpsecret",
    "mfasecret",
    "otpsecret",
    "backupcodes",
    "recoverycodes",
    "twofactorbackupcodes",
    "refreshtoken",
    "refreshtokenhash",
    "hashedrefreshtoken",
];

const PASSWORD: &[&str] = &["password", "passwd", "pwd"];

const PEOPLE: &[&str] = &[
    "user", "admin", "account", "member", "customer", "staff", "employee", "person", "profile",
];

const SIGN_IN: &[&str] = &["email", "username", "login", "phone", "userid"];

fn plain(name: &str) -> String {
    name.chars()
        .filter(|letter| *letter != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// A password of any form, which only says something about the record when somebody signs in with it.
fn is_password(name: &str) -> bool {
    PASSWORD.contains(&plain(name).as_str())
}

/// Whether the name alone says that the column may be a secret.
pub fn may_be_secret(name: &str) -> bool {
    let name = plain(name);
    ALWAYS.contains(&name.as_str()) || PASSWORD.contains(&name.as_str()) || name == "salt"
}

/// Whether `column` of a record of `model` with these other columns is a secret.
pub fn is_secret<'a>(column: &str, model: &str, columns: impl Iterator<Item = &'a str> + Clone) -> bool {
    let name = plain(column);
    if ALWAYS.contains(&name.as_str()) {
        return true;
    }
    if name == "salt" {
        return columns
            .clone()
            .any(|other| is_password(other) || ALWAYS.contains(&plain(other).as_str()));
    }
    if !PASSWORD.contains(&name.as_str()) {
        return false;
    }
    let model = plain(model);
    if columns
        .clone()
        .any(|other| matches!(plain(other).as_str(), "host" | "hostname" | "ssid"))
    {
        return false;
    }
    PEOPLE.iter().any(|person| model.contains(person))
        || columns
            .into_iter()
            .any(|other| SIGN_IN.contains(&plain(other).as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(column: &str, model: &str, columns: &[&str]) -> bool {
        is_secret(column, model, columns.iter().copied())
    }

    #[test]
    fn a_whole_name_counts() {
        assert!(secret("password_hash", "Upload", &[]));
        assert!(!secret("passwordChangedAt", "User", &[]));
        assert!(!secret("avatarHash", "User", &[]));
        assert!(!secret("apiKey", "User", &[]));
    }

    #[test]
    fn a_plain_password_needs_a_record_that_signs_in() {
        assert!(secret("password", "User", &[]));
        assert!(secret("password", "Shop", &["email"]));
        assert!(!secret("password", "Link", &["slug"]));
        assert!(!secret("password", "MailAccount", &["host", "username"]));
        assert!(!secret("salt", "Upload", &["hash"]));
    }
}
