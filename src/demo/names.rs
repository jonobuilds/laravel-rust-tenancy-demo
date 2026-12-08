//! Random adjective-animal workspace keys, such as `quiet-otter`.

const ADJECTIVES: &[&str] = &[
    "amber", "bold", "brave", "bright", "calm", "clever", "cosy", "crisp", "curious", "dapper", "eager", "fancy",
    "fleet", "gentle", "glad", "golden", "grand", "happy", "humble", "jolly", "keen", "kind", "lively", "lucky",
    "merry", "mighty", "misty", "nimble", "noble", "plucky", "polite", "proud", "quick", "quiet", "rapid", "rosy",
    "rustic", "silver", "sleepy", "snug", "spry", "steady", "sunny", "swift", "tidy", "tiny", "witty", "zesty",
];

const ANIMALS: &[&str] = &[
    "badger", "beaver", "bison", "crane", "dingo", "dolphin", "falcon", "ferret", "finch", "fox", "gecko", "heron",
    "ibis", "jackal", "koala", "lemur", "lynx", "marten", "mole", "moose", "newt", "ocelot", "orca", "osprey", "otter",
    "owl", "panda", "puffin", "quail", "rabbit", "raven", "robin", "seal", "shrew", "sloth", "stoat", "swan", "tapir",
    "tern", "toad", "vole", "walrus", "weasel", "wombat", "wren", "yak", "zebra",
];

/// Keys the demo never hands out: the showcases, and names that read as part of the site.
pub const RESERVED: &[&str] = &["acme", "globex", "www", "admin", "api", "app", "demo", "t"];

/// A random key: an adjective and an animal.
#[must_use]
pub fn random_key() -> String {
    let adjective = ADJECTIVES[fastrand::usize(..ADJECTIVES.len())];
    let animal = ANIMALS[fastrand::usize(..ANIMALS.len())];
    format!("{adjective}-{animal}")
}

/// A random key with a short number on the end, for when the plain ones keep colliding.
#[must_use]
pub fn random_key_with_number() -> String {
    format!("{}-{}", random_key(), fastrand::u16(10..100))
}

/// `quiet-otter` → `Quiet Otter`.
#[must_use]
pub fn display_name(key: &str) -> String {
    key.split('-')
        .filter(|part| part.parse::<u32>().is_err())
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().collect::<String>() + chars.as_str()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_valid_tenant_keys() {
        for _ in 0..200 {
            let key = random_key_with_number();
            assert!(key.len() <= 64);
            assert!(
                key.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            );
            assert!(!RESERVED.contains(&key.as_str()));
        }
        assert_eq!(display_name("quiet-otter"), "Quiet Otter");
        assert_eq!(display_name("quiet-otter-42"), "Quiet Otter");
    }
}
