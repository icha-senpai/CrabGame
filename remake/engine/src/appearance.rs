use crate::{Player, catalog::DATA};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Title,
    Avatar,
    Tint,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Title, Self::Avatar, Self::Tint];
    pub fn key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Avatar => "avatar",
            Self::Tint => "tint",
        }
    }
    pub fn options(self) -> &'static [Cosmetic] {
        match self {
            Self::Title => &DATA.appearance.titles,
            Self::Avatar => &DATA.appearance.avatars,
            Self::Tint => &DATA.appearance.tints,
        }
    }
    pub fn find(self, id: &str) -> Option<&'static Cosmetic> {
        self.options().iter().find(|c| c.id == id)
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

#[derive(Deserialize)]
pub struct Rules {
    pub titles: Vec<Cosmetic>,
    pub avatars: Vec<Cosmetic>,
    pub tints: Vec<Cosmetic>,
}
#[derive(Deserialize)]
pub struct Cosmetic {
    pub id: String,
    pub name: Option<String>,
    #[serde(rename = "of", default)]
    pub of: bool,
    pub ach: Option<String>,
    pub lives: Option<u64>,
    pub beasts: Option<u64>,
    pub festival: Option<String>,
    pub omen: Option<OmenUnlock>,
}
#[derive(Deserialize)]
pub struct OmenUnlock {
    pub seen: Option<String>,
    pub kill: Option<String>,
    pub n: Option<u64>,
    pub wishes: Option<u64>,
}

/// Equipped cosmetics are separate from the creator-validated profile. Rebirth
/// can rebuild the starter kit without accepting locked portraits on creation.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Appearance {
    title: Option<String>,
    avatar: Option<String>,
    tint: Option<String>,
}

impl Cosmetic {
    pub fn label(&self) -> Cow<'_, str> {
        if let Some(name) = &self.name {
            Cow::Borrowed(name)
        } else if self.id.starts_with('#') {
            Cow::Borrowed(&self.id)
        } else {
            let mut chars = self.id.chars();
            let Some(first) = chars.next() else {
                return Cow::Borrowed("");
            };
            Cow::Owned(format!(
                "{}{}",
                first.to_uppercase(),
                chars.as_str().replace('-', " ")
            ))
        }
    }
}

impl Player {
    pub fn equipped_cosmetic(&self, kind: Kind) -> Option<&str> {
        let saved = match kind {
            Kind::Title => &self.appearance.title,
            Kind::Avatar => &self.appearance.avatar,
            Kind::Tint => &self.appearance.tint,
        };
        saved
            .as_deref()
            .filter(|id| {
                kind.find(id)
                    .is_some_and(|c| self.cosmetic_unlocked(kind, c))
            })
            .or(match kind {
                Kind::Title => None,
                Kind::Avatar => Some(self.profile.avatar.as_str()),
                Kind::Tint => Some(self.profile.tint.as_str()),
            })
    }
    pub fn portrait(&self) -> (&str, &str) {
        (
            self.equipped_cosmetic(Kind::Avatar)
                .unwrap_or(&self.profile.avatar),
            self.equipped_cosmetic(Kind::Tint)
                .unwrap_or(&self.profile.tint),
        )
    }
    pub fn titled_name(&self) -> Cow<'_, str> {
        let name = &self.profile.name;
        if let Some(title) = self
            .equipped_cosmetic(Kind::Title)
            .and_then(|id| Kind::Title.find(id))
        {
            Cow::Owned(format!(
                "{name}{}{}",
                if title.of { " " } else { ", " },
                title.label()
            ))
        } else {
            Cow::Borrowed(name)
        }
    }
    pub fn cosmetic_unlocked(&self, kind: Kind, entry: &Cosmetic) -> bool {
        if let Some(id) = &entry.ach {
            return self.story.achievements.contains_key(id);
        }
        if let Some(n) = entry.lives {
            return self.aether.count >= n;
        }
        if let Some(n) = entry.beasts {
            return self.lodge.beast_kills >= n;
        }
        if entry.festival.is_some() {
            return self
                .festivals
                .cosmetics
                .contains(&format!("{}:{}", kind.key(), entry.id));
        }
        if let Some(omen) = &entry.omen {
            let n = omen.n.unwrap_or(1);
            if let Some(id) = &omen.seen {
                return self.omens.seen.get(id).copied().unwrap_or(0) >= n;
            }
            if let Some(id) = &omen.kill {
                return self.omens.kills.get(id).copied().unwrap_or(0) >= n;
            }
            if let Some(n) = omen.wishes {
                return self.wishes() >= n;
            }
        }
        true
    }
    pub(crate) fn equip_cosmetic(&mut self, kind: Kind, id: Option<String>) -> Result<(), String> {
        if let Some(id) = &id {
            let entry = kind.find(id).ok_or("That cosmetic doesn't exist.")?;
            if !self.cosmetic_unlocked(kind, entry) {
                return Err("That cosmetic is still locked.".into());
            }
        }
        match kind {
            Kind::Title => self.appearance.title = id,
            Kind::Avatar => self.appearance.avatar = id,
            Kind::Tint => self.appearance.tint = id,
        }
        Ok(())
    }
}
