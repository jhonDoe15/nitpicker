//! What a name says about the code behind it: a check of who is signed in, a secret, a counter, an id.
use regex::Regex;
use std::sync::LazyLock;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("pattern")
}

/// Asks who is signed in, whatever it is given.
static CHECK: LazyLock<Regex> = LazyLock::new(|| {
    let asks = "require|assert|ensure|check|verify|validate|with|must|is|has|need|enforce|authorize|guard|protect";
    let reads = "get|load|read|fetch|resolve|current|use";
    let who = "Session|CurrentUser|Auth|Authed|Authenticated|Authentication|Authorized|Authorization|LoggedIn|\
               LoggedInUser|SignedIn|SignedInUser|AuthUser|SessionUser|Viewer|Principal";
    let role = "User|UserId|Admin|Permission|Permissions|Role|Roles|Access|Owner|Ownership|Member|Membership|Actor";
    pattern(&format!(
        r"(?x)
            ^(?:auth|_auth|currentUser|validateRequest|authenticate\w*|authorize\w*|protect
            |(?:{asks})\w*(?:{who}|{role})|(?:{reads})\w*(?:{who})|(?:{asks}|{reads})(?:Auth|Session
            |CurrentUser|Admin)\w*)$",
    ))
});
/// Asks who is signed in when it is given nothing: `getUser()`, not `getUser(id)`.
static OWN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?x)
            ^(?:get|load|read|fetch|resolve|current)\w*(?:User|UserId|Admin|AdminId|Member|Me|Actor|Role
            |Account|Profile|Claims)$",
    )
});
/// May have to do with who calls; the words of the name, joined by `_`.
static HINT: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?x)
            _(?:auth\w*|authenticat\w*|session\w*|permissions?|permitted|access|login|logged|log_in|signed
            |guard\w*|protect\w*|admin|owner\w*|owns|own|current|me|roles?|acl|rbac|policy|policies|tokens?
            |secret|captcha|recaptcha|turnstile|csrf|verif\w*|signature|jwt|cookies?|headers?|tenant|viewer
            |identity|ability|allow\w*|restrict\w*|forbid\w*|privilege\w*|can|must|require|ensure\w*|assert\w*
            |enforce\w*|authoriz\w*|clerk|supertokens|workos|kinde|lucia|passport)_",
    )
});
/// Changes something, whatever else the name says: `createAdminClient`, `updateRole`.
static CHANGES: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"^(?:create|update|delete|remove|set|add|insert|list|find|send|save|upsert|revoke|clear)[A-Z]|Client$")
});
static SECRET: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)token|secret|signature|\botp\b|passcode|password|\bpin\b|captcha|nonce|api_?key|_hash$|Hash$")
});
/// Open to everyone on purpose, or a way to sign in: how the name starts, its words joined by `_`.
static OPEN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?x)
            ^_(?:(?:do|handle|on|process|user|send)_)?(?:sign_?(?:in|up|out)|log_?(?:in|out)|register|registration
            |verify|confirm|reset_password|forgot|subscribe|unsubscribe|track|record|accept|decline|like|unlike|vote
            |rsvp|increment|seed|visit|view|redeem)_",
    )
});
/// Things that visitors have without an account.
static VISITOR: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"_(?:guest|anonymous|newsletter|waitlist|cart|cron|demo)_"));
static COUNTER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?x)
            _(?:views?|counts?|counter|clicks?|likes?|votes?|upvotes?|downvotes?|downloads?|plays?|shares?|impressions?
            |hits?|visits?|opens?|reads?|usage|uses?)_$|^_last_",
    )
});
static ID: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:_?id|slug|uuid)s?$|Ids?$|ID$|_ids?$|Slug$|_slug$|[Uu]uid$"));
static PRIVILEGED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)admin|service|privileged|bypass"));

pub fn is_check(name: &str, given_nothing: bool) -> bool {
    let checkout = name.contains("Checkout") || name.contains("Client");
    !checkout && (CHECK.is_match(name) || given_nothing && OWN.is_match(name))
}

pub fn hints_at_check(name: &str) -> bool {
    HINT.is_match(&words(name)) && !CHANGES.is_match(name)
}

pub fn is_secret(name: &str) -> bool {
    SECRET.is_match(name)
}

/// `_delete_post_` for `deletePost`, and the same for a package such as `next-auth/react`.
fn words(name: &str) -> String {
    let mut words = "_".to_string();
    let mut was_upper = false;
    for letter in name.chars() {
        let splits = letter.is_uppercase() && !was_upper || !letter.is_alphanumeric();
        if splits && !words.ends_with('_') {
            words.push('_');
        }
        was_upper = letter.is_uppercase();
        words.extend(letter.to_lowercase().filter(|letter| letter.is_alphanumeric()));
    }
    words + "_"
}

pub fn is_open(action: &str) -> bool {
    {
        let words = words(action);
        OPEN.is_match(&words) || VISITOR.is_match(&words)
    }
}

pub fn is_counter(name: &str) -> bool {
    COUNTER.is_match(&words(name))
}

pub fn is_id(name: &str) -> bool {
    ID.is_match(name)
}

pub fn is_privileged(name: &str) -> bool {
    PRIVILEGED.is_match(name)
}

pub fn is_change(name: &str) -> bool {
    CHANGES.is_match(name)
        || name.starts_with("find")
        || matches!(name, "create" | "update" | "delete" | "save" | "aggregate")
}
