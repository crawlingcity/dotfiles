use std::collections::HashMap;

/// Static metadata for a Deadlock hero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeroInfo {
    /// Numeric Valve hero ID from Deadlock assets (0 if unknown fallback hero).
    pub id: u32,
    /// Canonical internal key (always lowercase with `hero_` prefix).
    pub key: String,
    /// Display name (e.g. "Mo & Krill", "Grey Talon").
    pub name: String,
    /// Clean hyphenated slug without `&` (e.g. "mo-krill", "grey-talon", "the-doorman").
    pub slug: String,
    /// Statlocker hero-library slug (e.g. "mo-%26-krill", "grey-talon", "the-doorman").
    pub statlocker_slug: String,
    /// Hyphenated slug with `&` replaced by `and` (e.g. "mo-and-krill").
    pub slug_and: String,
}

struct StaticHero {
    id: u32,
    canonical_key: &'static str,
    aliases: &'static [&'static str],
    name: &'static str,
    slug: &'static str,
    statlocker_slug: &'static str,
    slug_and: &'static str,
}

/// All currently playable Deadlock heroes plus VMDL folder aliases observed in `console.log`.
const HEROES: &[StaticHero] = &[
    StaticHero { id: 6,  canonical_key: "hero_atlas",       aliases: &["hero_abrams"],            name: "Abrams",        slug: "abrams",        statlocker_slug: "abrams",        slug_and: "abrams" },
    StaticHero { id: 77, canonical_key: "hero_fencer",      aliases: &["hero_apollo"],            name: "Apollo",        slug: "apollo",        statlocker_slug: "apollo",        slug_and: "apollo" },
    StaticHero { id: 88, canonical_key: "hero_baba",        aliases: &[],                         name: "Baba",          slug: "baba",          statlocker_slug: "baba",          slug_and: "baba" },
    StaticHero { id: 15, canonical_key: "hero_bebop",       aliases: &[],                         name: "Bebop",         slug: "bebop",         statlocker_slug: "bebop",         slug_and: "bebop" },
    StaticHero { id: 72, canonical_key: "hero_punkgoat",    aliases: &["hero_billy"],             name: "Billy",         slug: "billy",         statlocker_slug: "billy",         slug_and: "billy" },
    StaticHero { id: 16, canonical_key: "hero_nano",        aliases: &["hero_calico"],            name: "Calico",        slug: "calico",        statlocker_slug: "calico",        slug_and: "calico" },
    StaticHero { id: 81, canonical_key: "hero_unicorn",     aliases: &["hero_celeste"],           name: "Celeste",       slug: "celeste",       statlocker_slug: "celeste",       slug_and: "celeste" },
    StaticHero { id: 78, canonical_key: "hero_deadpack",    aliases: &["hero_deadman_danny"],     name: "Deadman Danny", slug: "deadman-danny", statlocker_slug: "deadman-danny", slug_and: "deadman-danny" },
    StaticHero { id: 64, canonical_key: "hero_drifter",     aliases: &[],                         name: "Drifter",       slug: "drifter",       statlocker_slug: "drifter",       slug_and: "drifter" },
    StaticHero { id: 11, canonical_key: "hero_dynamo",      aliases: &[],                         name: "Dynamo",        slug: "dynamo",        statlocker_slug: "dynamo",        slug_and: "dynamo" },
    StaticHero { id: 76, canonical_key: "hero_necro",       aliases: &["hero_graves"],            name: "Graves",        slug: "graves",        statlocker_slug: "graves",        slug_and: "graves" },
    StaticHero { id: 17, canonical_key: "hero_orion",       aliases: &["hero_archer", "hero_grey_talon"], name: "Grey Talon", slug: "grey-talon", statlocker_slug: "grey-talon", slug_and: "grey-talon" },
    StaticHero { id: 13, canonical_key: "hero_haze",        aliases: &[],                         name: "Haze",          slug: "haze",          statlocker_slug: "haze",          slug_and: "haze" },
    StaticHero { id: 14, canonical_key: "hero_astro",       aliases: &["hero_holliday"],          name: "Holliday",      slug: "holliday",      statlocker_slug: "holliday",      slug_and: "holliday" },
    StaticHero { id: 1,  canonical_key: "hero_inferno",     aliases: &["hero_infernus"],          name: "Infernus",      slug: "infernus",      statlocker_slug: "infernus",      slug_and: "infernus" },
    StaticHero { id: 20, canonical_key: "hero_tengu",       aliases: &["hero_ivy"],               name: "Ivy",           slug: "ivy",           statlocker_slug: "ivy",           slug_and: "ivy" },
    StaticHero { id: 12, canonical_key: "hero_kelvin",      aliases: &[],                         name: "Kelvin",        slug: "kelvin",        statlocker_slug: "kelvin",        slug_and: "kelvin" },
    StaticHero { id: 4,  canonical_key: "hero_ghost",       aliases: &["hero_geist", "hero_lady_geist"], name: "Lady Geist", slug: "lady-geist", statlocker_slug: "lady-geist", slug_and: "lady-geist" },
    StaticHero { id: 31, canonical_key: "hero_lash",        aliases: &[],                         name: "Lash",          slug: "lash",          statlocker_slug: "lash",          slug_and: "lash" },
    StaticHero { id: 8,  canonical_key: "hero_forge",       aliases: &["hero_mcginnis"],          name: "McGinnis",      slug: "mcginnis",      statlocker_slug: "mcginnis",      slug_and: "mcginnis" },
    StaticHero { id: 63, canonical_key: "hero_vampirebat",  aliases: &["hero_mina"],              name: "Mina",          slug: "mina",          statlocker_slug: "mina",          slug_and: "mina" },
    StaticHero { id: 52, canonical_key: "hero_mirage",      aliases: &[],                         name: "Mirage",        slug: "mirage",        statlocker_slug: "mirage",        slug_and: "mirage" },
    StaticHero { id: 18, canonical_key: "hero_krill",       aliases: &["hero_digger", "hero_mo_and_krill"], name: "Mo & Krill", slug: "mo-krill", statlocker_slug: "mo-%26-krill", slug_and: "mo-and-krill" },
    StaticHero { id: 87, canonical_key: "hero_nurse",       aliases: &["hero_nurse_harrow"],      name: "Nurse Harrow",  slug: "nurse-harrow",  statlocker_slug: "nurse-harrow",  slug_and: "nurse-harrow" },
    StaticHero { id: 67, canonical_key: "hero_bookworm",    aliases: &["hero_paige"],             name: "Paige",         slug: "paige",         statlocker_slug: "paige",         slug_and: "paige" },
    StaticHero { id: 10, canonical_key: "hero_chrono",      aliases: &["hero_paradox"],           name: "Paradox",       slug: "paradox",       statlocker_slug: "paradox",       slug_and: "paradox" },
    StaticHero { id: 50, canonical_key: "hero_synth",       aliases: &["hero_pocket"],            name: "Pocket",        slug: "pocket",        statlocker_slug: "pocket",        slug_and: "pocket" },
    StaticHero { id: 84, canonical_key: "hero_ratking",     aliases: &["hero_rat_king"],          name: "Rat King",      slug: "rat-king",      statlocker_slug: "rat-king",      slug_and: "rat-king" },
    StaticHero { id: 79, canonical_key: "hero_familiar",    aliases: &["hero_rem"],               name: "Rem",           slug: "rem",           statlocker_slug: "rem",           slug_and: "rem" },
    StaticHero { id: 2,  canonical_key: "hero_gigawatt",    aliases: &["hero_gigawatt_prisoner", "hero_seven"], name: "Seven", slug: "seven", statlocker_slug: "seven", slug_and: "seven" },
    StaticHero { id: 19, canonical_key: "hero_shiv",        aliases: &[],                         name: "Shiv",          slug: "shiv",          statlocker_slug: "shiv",          slug_and: "shiv" },
    StaticHero { id: 80, canonical_key: "hero_werewolf",    aliases: &["hero_silver"],            name: "Silver",        slug: "silver",        statlocker_slug: "silver",        slug_and: "silver" },
    StaticHero { id: 60, canonical_key: "hero_magician",    aliases: &["hero_sinclair"],          name: "Sinclair",      slug: "sinclair",      statlocker_slug: "sinclair",      slug_and: "sinclair" },
    StaticHero { id: 85, canonical_key: "hero_chessmaster", aliases: &["hero_solomon"],           name: "Solomon",       slug: "solomon",       statlocker_slug: "solomon",       slug_and: "solomon" },
    StaticHero { id: 69, canonical_key: "hero_doorman",     aliases: &["hero_the_doorman"],       name: "The Doorman",   slug: "the-doorman",   statlocker_slug: "the-doorman",   slug_and: "the-doorman" },
    StaticHero { id: 65, canonical_key: "hero_priest",      aliases: &["hero_venator"],           name: "Venator",       slug: "venator",       statlocker_slug: "venator",       slug_and: "venator" },
    StaticHero { id: 66, canonical_key: "hero_frank",       aliases: &["hero_victor"],            name: "Victor",        slug: "victor",        statlocker_slug: "victor",        slug_and: "victor" },
    StaticHero { id: 3,  canonical_key: "hero_hornet",      aliases: &["hero_vindicta"],          name: "Vindicta",      slug: "vindicta",      statlocker_slug: "vindicta",      slug_and: "vindicta" },
    StaticHero { id: 86, canonical_key: "hero_artist",      aliases: &["hero_violet"],            name: "Violet",        slug: "violet",        statlocker_slug: "violet",        slug_and: "violet" },
    StaticHero { id: 35, canonical_key: "hero_viscous",     aliases: &[],                         name: "Viscous",       slug: "viscous",       statlocker_slug: "viscous",       slug_and: "viscous" },
    StaticHero { id: 58, canonical_key: "hero_viper",       aliases: &["hero_vyper"],             name: "Vyper",         slug: "vyper",         statlocker_slug: "vyper",         slug_and: "vyper" },
    StaticHero { id: 25, canonical_key: "hero_warden",      aliases: &[],                         name: "Warden",        slug: "warden",        statlocker_slug: "warden",        slug_and: "warden" },
    StaticHero { id: 7,  canonical_key: "hero_wraith",      aliases: &[],                         name: "Wraith",        slug: "wraith",        statlocker_slug: "wraith",        slug_and: "wraith" },
    StaticHero { id: 27, canonical_key: "hero_yamato",      aliases: &[],                         name: "Yamato",        slug: "yamato",        statlocker_slug: "yamato",        slug_and: "yamato" },
];

impl StaticHero {
    fn to_info(&self) -> HeroInfo {
        HeroInfo {
            id: self.id,
            key: self.canonical_key.to_string(),
            name: self.name.to_string(),
            slug: self.slug.to_string(),
            statlocker_slug: self.statlocker_slug.to_string(),
            slug_and: self.slug_and.to_string(),
        }
    }
}

/// Normalize a raw hero token from `console.log` into a canonical `hero_<name>` key.
///
/// Strips trailing version suffixes (`_v2`, `_v3`, ...) and maps known VMDL folder aliases
/// to the canonical internal `hero_*` key.
pub fn normalize_hero_key(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    let stripped_version = if let Some(pos) = lower.rfind('_') {
        let suffix = &lower[pos + 1..];
        let is_version = suffix.starts_with('v')
            && suffix.len() > 1
            && suffix[1..].bytes().all(|b| b.is_ascii_digit());
        if is_version {
            &lower[..pos]
        } else {
            lower.as_str()
        }
    } else {
        lower.as_str()
    };

    let prefixed = if stripped_version.starts_with("hero_") {
        stripped_version.to_string()
    } else {
        format!("hero_{stripped_version}")
    };

    for hero in HEROES {
        if hero.canonical_key == prefixed || hero.aliases.contains(&prefixed.as_str()) {
            return hero.canonical_key.to_string();
        }
    }

    prefixed
}

/// Resolve a `console.log` hero token (or user-provided hero name/slug/key) to `HeroInfo`.
/// Unknown future heroes fall back cleanly to a synthesized display name and slug.
pub fn resolve_hero(raw: &str) -> HeroInfo {
    let query = raw.trim().to_ascii_lowercase();

    // First try direct match against display name, slugs, or raw key.
    for hero in HEROES {
        if hero.canonical_key == query
            || hero.aliases.contains(&query.as_str())
            || hero.name.eq_ignore_ascii_case(&query)
            || hero.slug == query
            || hero.slug_and == query
            || hero.statlocker_slug.eq_ignore_ascii_case(&query)
        {
            return hero.to_info();
        }
    }

    // Next try normalized `hero_*` lookup (handles VMDL folder names & `_v2` suffixes).
    let normalized = normalize_hero_key(&query);
    for hero in HEROES {
        if hero.canonical_key == normalized {
            return hero.to_info();
        }
    }

    // Graceful fallback for any newly added Deadlock hero not yet in the static table.
    let bare = normalized.trim_start_matches("hero_");
    let slug = bare.replace('_', "-");
    let display = bare
        .split(['_', '-'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    HeroInfo {
        id: 0,
        key: normalized,
        name: display,
        slug: slug.clone(),
        statlocker_slug: slug.clone(),
        slug_and: slug,
    }
}

/// Return all known playable heroes sorted alphabetically by display name.
pub fn all_heroes() -> Vec<HeroInfo> {
    HEROES.iter().map(StaticHero::to_info).collect()
}

/// Build the target URL for a hero using `url_template` and optional per-hero overrides.
///
/// Supported placeholders in `url_template`:
/// - `{statlocker_slug}`: e.g. `mo-%26-krill`, `grey-talon`
/// - `{slug}`:            e.g. `mo-krill`, `grey-talon`
/// - `{slug_and}`:        e.g. `mo-and-krill`, `grey-talon`
/// - `{name}`:            URL-encoded display name, e.g. `Mo%20%26%20Krill`
/// - `{key}`:             internal key, e.g. `hero_krill`
/// - `{id}`:              numeric hero ID, e.g. `18`
///
/// If an entry exists in `overrides` (matched by `hero.key`, `hero.slug`, or lowercase `hero.name`):
/// - If the override starts with `http://` or `https://`, it is used as the full URL verbatim.
/// - Otherwise it replaces the slug placeholders in `url_template`.
pub fn build_url(
    hero: &HeroInfo,
    url_template: &str,
    overrides: &HashMap<String, String>,
) -> String {
    let custom = overrides
        .get(&hero.key)
        .or_else(|| overrides.get(&hero.slug))
        .or_else(|| overrides.get(&hero.name.to_ascii_lowercase()));

    if let Some(ov) = custom {
        if ov.starts_with("http://") || ov.starts_with("https://") {
            return ov.clone();
        }
        return url_template
            .replace("{statlocker_slug}", ov)
            .replace("{slug}", ov)
            .replace("{slug_and}", ov)
            .replace("{name}", &percent_encode(&hero.name))
            .replace("{key}", &hero.key)
            .replace("{id}", &hero.id.to_string());
    }

    url_template
        .replace("{statlocker_slug}", &hero.statlocker_slug)
        .replace("{slug}", &hero.slug)
        .replace("{slug_and}", &hero.slug_and)
        .replace("{name}", &percent_encode(&hero.name))
        .replace("{key}", &hero.key)
        .replace("{id}", &hero.id.to_string())
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                use std::fmt::Write as _;
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_vmdl_aliases_and_versions() {
        assert_eq!(normalize_hero_key("abrams_v2"), "hero_atlas");
        assert_eq!(normalize_hero_key("hero_archer"), "hero_orion");
        assert_eq!(normalize_hero_key("digger"), "hero_krill");
        assert_eq!(normalize_hero_key("gigawatt_prisoner_v3"), "hero_gigawatt");
        assert_eq!(normalize_hero_key("hero_newchar_v2"), "hero_newchar");
    }

    #[test]
    fn builds_statlocker_and_buildlocker_urls() {
        let mo = resolve_hero("digger");
        assert_eq!(mo.name, "Mo & Krill");
        assert_eq!(
            build_url(
                &mo,
                "https://statlocker.gg/heroes/hero-library/{statlocker_slug}",
                &HashMap::new()
            ),
            "https://statlocker.gg/heroes/hero-library/mo-%26-krill"
        );
        assert_eq!(
            build_url(
                &mo,
                "https://buildlocker.gg/builds/hero/{slug}",
                &HashMap::new()
            ),
            "https://buildlocker.gg/builds/hero/mo-krill"
        );
    }

    #[test]
    fn respects_full_url_and_slug_overrides() {
        let infernus = resolve_hero("hero_inferno");
        let mut overrides = HashMap::new();
        overrides.insert(
            "hero_inferno".to_string(),
            "https://example.com/custom-infernus".to_string(),
        );
        assert_eq!(
            build_url(
                &infernus,
                "https://statlocker.gg/heroes/hero-library/{statlocker_slug}",
                &overrides
            ),
            "https://example.com/custom-infernus"
        );

        overrides.insert("hero_inferno".to_string(), "flame-boy".to_string());
        assert_eq!(
            build_url(
                &infernus,
                "https://statlocker.gg/heroes/hero-library/{statlocker_slug}",
                &overrides
            ),
            "https://statlocker.gg/heroes/hero-library/flame-boy"
        );
    }

    #[test]
    fn synthesizes_unknown_future_hero() {
        let h = resolve_hero("hero_clockwork_knight_v2");
        assert_eq!(h.key, "hero_clockwork_knight");
        assert_eq!(h.name, "Clockwork Knight");
        assert_eq!(h.slug, "clockwork-knight");
    }
}
