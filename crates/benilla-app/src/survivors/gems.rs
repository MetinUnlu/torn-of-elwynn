//! Local mod: PoE-inspired Support Gems, skill tags, and damage schools.

use super::data::{AbilityDef, Kind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DamageSchool {
    Physical,
    Fire,
    Frost,
    Shadow,
    Holy,
    Nature,
}

impl DamageSchool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Physical => "Physical",
            Self::Fire => "Fire",
            Self::Frost => "Frost",
            Self::Shadow => "Shadow",
            Self::Holy => "Holy",
            Self::Nature => "Nature",
        }
    }

    pub fn color(self) -> bevy::prelude::Color {
        use bevy::prelude::Color;
        match self {
            Self::Physical => Color::srgb(0.88, 0.80, 0.65),
            Self::Fire => Color::srgb(1.0, 0.48, 0.22),
            Self::Frost => Color::srgb(0.45, 0.82, 1.0),
            Self::Shadow => Color::srgb(0.76, 0.45, 1.0),
            Self::Holy => Color::srgb(1.0, 0.90, 0.45),
            Self::Nature => Color::srgb(0.45, 0.94, 0.50),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct SkillTags(pub u16);

impl SkillTags {
    pub const MELEE: u16 = 1 << 0;
    pub const PROJECTILE: u16 = 1 << 1;
    pub const SPELL: u16 = 1 << 2;
    pub const AOE: u16 = 1 << 3;
    pub const DURATION: u16 = 1 << 4;
    pub const DEFENSE: u16 = 1 << 5;

    pub fn has(self, mask: u16) -> bool {
        self.0 & mask != 0
    }

    pub fn format(self) -> String {
        let mut parts = Vec::new();
        if self.has(Self::MELEE) {
            parts.push("Melee");
        }
        if self.has(Self::PROJECTILE) {
            parts.push("Projectile");
        }
        if self.has(Self::SPELL) {
            parts.push("Spell");
        }
        if self.has(Self::AOE) {
            parts.push("AoE");
        }
        if self.has(Self::DURATION) {
            parts.push("Duration");
        }
        if self.has(Self::DEFENSE) {
            parts.push("Defense");
        }
        if parts.is_empty() {
            "Active".into()
        } else {
            parts.join(", ")
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SkillProfile {
    pub tags: SkillTags,
    pub school: DamageSchool,
}

/// Maps any `AbilityDef` in `data.rs` to its PoE-style Skill Tags and Damage School.
pub(super) fn ability_profile(def: &AbilityDef) -> SkillProfile {
    let school = match def.key {
        "fireball" | "flamestrike" | "fire_blast" | "blast_wave" | "pyroblast" | "immolate"
        | "rain_of_fire" | "hellfire" | "searing_pain" | "explosive_trap" | "flame_shock"
        | "searing_totem" | "magma_totem" => DamageSchool::Fire,
        "frostbolt" | "frost_nova" | "blizzard" | "cone_of_cold" | "frost_shock" => {
            DamageSchool::Frost
        }
        "shadow_word_pain" | "mind_blast" | "psychic_scream" | "shadow_bolt" | "corruption"
        | "curse_of_agony" | "death_coil" | "shadowburn" => DamageSchool::Shadow,
        "smite" | "holy_fire" | "holy_nova" | "power_word_shield" | "hammer_of_wrath"
        | "consecration" | "holy_shock" | "exorcism" | "holy_wrath" | "hammer_of_justice"
        | "divine_shield" | "judgement" | "arcane_missiles" | "arcane_explosion" => {
            DamageSchool::Holy
        }
        "lightning_bolt" | "chain_lightning" | "earth_shock" | "lightning_shield" | "wrath"
        | "moonfire" | "starfire" | "hurricane" | "insect_swarm" | "entangling_roots"
        | "thorns" | "rejuvenation" => DamageSchool::Nature,
        _ => DamageSchool::Physical,
    };

    let is_bow_or_thrown = matches!(
        def.key,
        "arcane_shot" | "multi_shot" | "serpent_sting" | "concussive_shot" | "aimed_shot"
    );
    let mut tags = 0u16;
    match def.kind {
        Kind::Melee => {
            tags |= SkillTags::MELEE | SkillTags::AOE;
        }
        Kind::Bolt | Kind::Chain => {
            tags |= SkillTags::PROJECTILE;
            if !is_bow_or_thrown {
                tags |= SkillTags::SPELL;
            }
        }
        Kind::Nova | Kind::Cone | Kind::Aura => {
            tags |= SkillTags::AOE | SkillTags::SPELL;
        }
        Kind::Ground | Kind::GroundSelf | Kind::Totem => {
            tags |= SkillTags::AOE | SkillTags::SPELL | SkillTags::DURATION;
        }
        Kind::Strike | Kind::Dot => {
            if !is_bow_or_thrown {
                tags |= SkillTags::SPELL;
            } else {
                tags |= SkillTags::PROJECTILE;
            }
            if def.duration > 0.0 {
                tags |= SkillTags::DURATION;
            }
        }
        Kind::Orbit => {
            tags |= SkillTags::SPELL | SkillTags::AOE;
        }
        Kind::Shield | Kind::Immune | Kind::Thorns | Kind::Heal => {
            tags |= SkillTags::SPELL | SkillTags::DEFENSE | SkillTags::DURATION;
        }
    }

    SkillProfile {
        tags: SkillTags(tags),
        school,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum SupportKind {
    Multistrike,
    MultiProjectile,
    IncreasedArea,
    FasterCasting,
    Empower,
    CritStrikes,
    Chain,
    LifeLeech,
    Ignite,
    Frostbite,
    // Local mod: trade-off gems for stranger builds.
    GreaterMultipleProjectiles,
    ConcentratedEffect,
    SpellEcho,
    Brutality,
    ElementalFocus,
    Fork,
    Inspiration,
    SwiftAffliction,
    // Local mod: third wave.
    ViciousProjectiles,
    MeleeSplash,
    Ruthless,
    ArcaneSurge,
    AssassinsMark,
    // Local mod (VISION 8.2): trigger gems fire the skill by themselves on an event.
    CastOnKill,
    CastOnCrit,
    CastWhenHit,
    CastOnBossHit,
    // Local mod (VISION 8.2): fourth wave.
    Overcharge,
    CullingStrike,
    LifeGainOnHit,
    Minefield,
    ControlledDestruction,
    FasterProjectiles,
}

/// Local mod (VISION 8.2): what fires a skill supported by a trigger gem.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Trigger {
    Kill,
    Crit,
    Hurt,
    BossHit,
}

impl Trigger {
    /// The bit this event sets in `Run::trigger_events`.
    pub fn bit(self) -> u8 {
        match self {
            Self::Kill => 1,
            Self::Crit => 2,
            Self::Hurt => 4,
            Self::BossHit => 8,
        }
    }

    /// The internal cooldown: at most one trigger per this many seconds per skill.
    pub fn icd(self) -> f32 {
        match self {
            Self::Kill => 0.6,
            Self::Crit => 0.4,
            Self::Hurt => 1.0,
            Self::BossHit => 1.5,
        }
    }

    /// The hotbar glyph of a triggered slot (it has no key).
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Kill => "Kill",
            Self::Crit => "Crit",
            Self::Hurt => "Hurt",
            Self::BossHit => "Boss",
        }
    }
}

/// Local mod: Arcanist Lyra's shelf: ten gems that change with the road tier (drops bring the rest).
pub(super) fn vendor_stock(tier: u32) -> Vec<SupportKind> {
    let n = ALL_SUPPORTS.len();
    let start = (tier as usize * 7) % n;
    (0..10.min(n)).map(|k| ALL_SUPPORTS[(start + k) % n]).collect()
}

pub(super) static ALL_SUPPORTS: &[SupportKind] = &[
    SupportKind::Multistrike,
    SupportKind::MultiProjectile,
    SupportKind::IncreasedArea,
    SupportKind::FasterCasting,
    SupportKind::Empower,
    SupportKind::CritStrikes,
    SupportKind::Chain,
    SupportKind::LifeLeech,
    SupportKind::Ignite,
    SupportKind::Frostbite,
    SupportKind::GreaterMultipleProjectiles,
    SupportKind::ConcentratedEffect,
    SupportKind::SpellEcho,
    SupportKind::Brutality,
    SupportKind::ElementalFocus,
    SupportKind::Fork,
    SupportKind::Inspiration,
    SupportKind::SwiftAffliction,
    SupportKind::ViciousProjectiles,
    SupportKind::MeleeSplash,
    SupportKind::Ruthless,
    SupportKind::ArcaneSurge,
    SupportKind::AssassinsMark,
    SupportKind::CastOnKill,
    SupportKind::CastOnCrit,
    SupportKind::CastWhenHit,
    SupportKind::CastOnBossHit,
    SupportKind::Overcharge,
    SupportKind::CullingStrike,
    SupportKind::LifeGainOnHit,
    SupportKind::Minefield,
    SupportKind::ControlledDestruction,
    SupportKind::FasterProjectiles,
];

impl SupportKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Multistrike => "Multistrike Support",
            Self::MultiProjectile => "Multiple Projectiles Support",
            Self::IncreasedArea => "Increased Area Support",
            Self::FasterCasting => "Faster Casting Support",
            Self::Empower => "Empower Support",
            Self::CritStrikes => "Inc. Critical Strikes Support",
            Self::Chain => "Chain Support",
            Self::LifeLeech => "Life Leech Support",
            Self::Ignite => "Ignite Support",
            Self::Frostbite => "Frostbite Support",
            Self::GreaterMultipleProjectiles => "Greater Multiple Projectiles Support",
            Self::ConcentratedEffect => "Concentrated Effect Support",
            Self::SpellEcho => "Spell Echo Support",
            Self::Brutality => "Brutality Support",
            Self::ElementalFocus => "Elemental Focus Support",
            Self::Fork => "Fork Support",
            Self::Inspiration => "Inspiration Support",
            Self::SwiftAffliction => "Swift Affliction Support",
            Self::ViciousProjectiles => "Vicious Projectiles Support",
            Self::MeleeSplash => "Melee Splash Support",
            Self::Ruthless => "Ruthless Support",
            Self::ArcaneSurge => "Arcane Surge Support",
            Self::AssassinsMark => "Assassin's Mark Support",
            Self::CastOnKill => "Cast on Kill Support",
            Self::CastOnCrit => "Cast on Critical Strike Support",
            Self::CastWhenHit => "Cast when Damage Taken Support",
            Self::CastOnBossHit => "Cast on Boss Hit Support",
            Self::Overcharge => "Overcharge Support",
            Self::CullingStrike => "Culling Strike Support",
            Self::LifeGainOnHit => "Life Gain on Hit Support",
            Self::Minefield => "Minefield Support",
            Self::ControlledDestruction => "Controlled Destruction Support",
            Self::FasterProjectiles => "Faster Projectiles Support",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Multistrike => "Interface\\Icons\\INV_Misc_Gem_Bloodstone_01.blp",
            Self::MultiProjectile => "Interface\\Icons\\INV_Misc_Gem_Emerald_01.blp",
            Self::IncreasedArea => "Interface\\Icons\\INV_Misc_Gem_Opal_01.blp",
            Self::FasterCasting => "Interface\\Icons\\INV_Misc_Gem_01.blp",
            Self::Empower => "Interface\\Icons\\INV_Misc_Gem_Diamond_01.blp",
            Self::CritStrikes => "Interface\\Icons\\INV_Misc_Gem_Bloodstone_03.blp",
            Self::Chain => "Interface\\Icons\\INV_Misc_Gem_Amethyst_01.blp",
            Self::LifeLeech => "Interface\\Icons\\INV_Misc_Gem_02.blp",
            Self::Ignite => "Interface\\Icons\\INV_Misc_Gem_Crystal_01.blp",
            Self::Frostbite => "Interface\\Icons\\INV_Misc_Gem_Pearl_01.blp",
            Self::GreaterMultipleProjectiles => "Interface\\Icons\\INV_Misc_Gem_Emerald_03.blp",
            Self::ConcentratedEffect => "Interface\\Icons\\INV_Misc_Gem_Ruby_02.blp",
            Self::SpellEcho => "Interface\\Icons\\INV_Misc_Gem_Sapphire_02.blp",
            Self::Brutality => "Interface\\Icons\\INV_Misc_Gem_Bloodstone_02.blp",
            Self::ElementalFocus => "Interface\\Icons\\INV_Misc_Gem_Topaz_02.blp",
            Self::Fork => "Interface\\Icons\\INV_Misc_Gem_Variety_01.blp",
            Self::Inspiration => "Interface\\Icons\\INV_Misc_Gem_Diamond_02.blp",
            Self::SwiftAffliction => "Interface\\Icons\\INV_Misc_Gem_Amethyst_02.blp",
            Self::ViciousProjectiles => "Interface\\Icons\\INV_Misc_Gem_Emerald_02.blp",
            Self::MeleeSplash => "Interface\\Icons\\INV_Misc_Gem_Ruby_03.blp",
            Self::Ruthless => "Interface\\Icons\\INV_Misc_Gem_Bloodstone_01.blp",
            Self::ArcaneSurge => "Interface\\Icons\\INV_Misc_Gem_Sapphire_03.blp",
            Self::AssassinsMark => "Interface\\Icons\\INV_Misc_Gem_Topaz_03.blp",
            Self::CastOnKill => "Interface\\Icons\\INV_Misc_Gem_Bloodstone_02.blp",
            Self::CastOnCrit => "Interface\\Icons\\INV_Misc_Gem_Diamond_01.blp",
            Self::CastWhenHit => "Interface\\Icons\\INV_Misc_Gem_Opal_01.blp",
            Self::CastOnBossHit => "Interface\\Icons\\INV_Misc_Gem_Variety_01.blp",
            Self::Overcharge => "Interface\\Icons\\INV_Misc_Gem_Ruby_01.blp",
            Self::CullingStrike => "Interface\\Icons\\INV_Misc_Gem_Bloodstone_03.blp",
            Self::LifeGainOnHit => "Interface\\Icons\\INV_Misc_Gem_Pearl_01.blp",
            Self::Minefield => "Interface\\Icons\\INV_Misc_Gem_Topaz_01.blp",
            Self::ControlledDestruction => "Interface\\Icons\\INV_Misc_Gem_Sapphire_01.blp",
            Self::FasterProjectiles => "Interface\\Icons\\INV_Misc_Gem_Emerald_01.blp",
        }
    }

    pub fn price(self) -> u32 {
        match self {
            Self::Multistrike => 85,
            Self::MultiProjectile => 110,
            Self::IncreasedArea => 90,
            Self::FasterCasting => 95,
            Self::Empower => 130,
            Self::CritStrikes => 105,
            Self::Chain => 115,
            Self::LifeLeech => 95,
            Self::Ignite => 100,
            Self::Frostbite => 100,
            Self::GreaterMultipleProjectiles => 220,
            Self::ConcentratedEffect => 150,
            Self::SpellEcho => 200,
            Self::Brutality => 160,
            Self::ElementalFocus => 160,
            Self::Fork => 140,
            Self::Inspiration => 170,
            Self::SwiftAffliction => 140,
            Self::ViciousProjectiles => 150,
            Self::MeleeSplash => 130,
            Self::Ruthless => 160,
            Self::ArcaneSurge => 150,
            Self::AssassinsMark => 170,
            Self::CastOnKill | Self::CastOnCrit => 220,
            Self::CastWhenHit => 200,
            Self::CastOnBossHit => 240,
            Self::Overcharge => 160,
            Self::CullingStrike => 150,
            Self::LifeGainOnHit => 110,
            Self::Minefield => 180,
            Self::ControlledDestruction => 150,
            Self::FasterProjectiles => 120,
        }
    }

    pub fn tag_requirement(self) -> &'static str {
        match self {
            Self::Multistrike => "Requires Melee",
            Self::MultiProjectile => "Requires Projectile",
            Self::IncreasedArea => "Requires AoE, Melee, or Spell",
            Self::FasterCasting => "Requires Spell",
            Self::Chain => "Requires Projectile",
            Self::Ignite | Self::Frostbite => "Requires Offensive Skill",
            Self::Empower | Self::CritStrikes | Self::LifeLeech => "Supports Any Skill",
            Self::GreaterMultipleProjectiles | Self::Fork => "Requires Projectile",
            Self::ConcentratedEffect => "Requires AoE",
            Self::SpellEcho | Self::ElementalFocus => "Requires Spell",
            Self::Brutality => "Requires a Physical skill",
            Self::Inspiration => "Supports Any Skill",
            Self::SwiftAffliction => "Requires a Duration or damage-over-time skill",
            Self::ViciousProjectiles => "Requires Projectile",
            Self::MeleeSplash | Self::Ruthless => "Requires Melee",
            Self::ArcaneSurge => "Requires Spell",
            Self::AssassinsMark => "Supports Any Skill",
            Self::CastOnKill => "Requires Spell or AoE",
            Self::CastOnCrit | Self::CastOnBossHit => "Requires Spell",
            Self::CastWhenHit => "Supports Any Skill",
            Self::Overcharge | Self::LifeGainOnHit => "Supports Any Skill",
            Self::CullingStrike => "Requires Offensive Skill",
            Self::Minefield => "Requires a Ground skill",
            Self::ControlledDestruction => "Requires Spell",
            Self::FasterProjectiles => "Requires Projectile",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Multistrike => "+35% Extra Strike chance, +18% attack speed, -12% hit damage",
            Self::MultiProjectile => "Fires +3 additional projectiles in a fan, -15% hit damage",
            Self::IncreasedArea => "+38% Area of Effect and melee cleave radius",
            Self::FasterCasting => "+24% Spell cast and recharge speed",
            Self::Empower => "+28% increased total damage dealt by supported skill",
            Self::CritStrikes => "+14% Critical Strike chance and +25% Crit Multiplier",
            Self::Chain => "+1 extra bounce / target hit on projectiles",
            Self::LifeLeech => "Restores 2.5% Max HP when supported skill hits",
            Self::Ignite => "+25% Fire damage and inflicts a burning DoT",
            Self::Frostbite => "+25% Frost damage and chills targets (35% slow)",
            Self::GreaterMultipleProjectiles => "Fires +5 additional projectiles, -30% hit damage",
            Self::ConcentratedEffect => "+40% damage, -30% Area of Effect",
            Self::SpellEcho => "+50% chance to cast twice, -10% damage",
            Self::Brutality => "+40% damage for Physical skills",
            Self::ElementalFocus => "+35% damage, but the skill can never critically strike",
            Self::Fork => "+2 bounces and +1 projectile, -10% damage",
            Self::Inspiration => "+35% recharge speed, -15% damage",
            Self::SwiftAffliction => "+60% damage over time",
            Self::ViciousProjectiles => "+30% hit damage and +30% damage over time for projectiles",
            Self::MeleeSplash => "+50% melee area, -10% damage",
            Self::Ruthless => "+20% extra strike chance and +30% crit multiplier",
            Self::ArcaneSurge => "+15% cast speed and +15% spell damage",
            Self::AssassinsMark => "+20% crit chance, +50% crit multiplier, -15% damage",
            Self::CastOnKill => {
                "TRIGGER: casts itself when you kill an enemy (0.6 s), -10% damage; no key"
            }
            Self::CastOnCrit => {
                "TRIGGER: casts itself when you land a critical strike (0.4 s), -20% damage; no key"
            }
            Self::CastWhenHit => {
                "TRIGGER: casts itself when a hit takes 5% of your life (1 s), +15% damage; no key"
            }
            Self::CastOnBossHit => {
                "TRIGGER: casts itself when you hit a boss or elite (1.5 s), +25% damage; no key"
            }
            Self::Overcharge => "+60% damage, but 40% longer cooldown",
            Self::CullingStrike => "Kills normal monsters left under 10% life",
            Self::LifeGainOnHit => "+4 life and 0.4% max life per enemy hit",
            Self::Minefield => "Ground skills drop 2 extra smaller zones at 50% damage",
            Self::ControlledDestruction => "+30% spell damage, -10% critical strike chance",
            Self::FasterProjectiles => "+20% cast speed and +10% damage for projectiles",
        }
    }

    pub fn color(self) -> bevy::prelude::Color {
        use bevy::prelude::Color;
        match self {
            Self::Multistrike | Self::Empower | Self::Ignite => Color::srgb(0.95, 0.36, 0.32),
            Self::MultiProjectile | Self::Chain | Self::CritStrikes => {
                Color::srgb(0.32, 0.90, 0.45)
            }
            Self::FasterCasting | Self::IncreasedArea | Self::Frostbite => {
                Color::srgb(0.36, 0.68, 1.0)
            }
            Self::LifeLeech => Color::srgb(0.85, 0.42, 0.92),
            Self::Brutality | Self::ConcentratedEffect => Color::srgb(0.95, 0.36, 0.32),
            Self::GreaterMultipleProjectiles | Self::Fork => Color::srgb(0.32, 0.90, 0.45),
            Self::SpellEcho | Self::ElementalFocus | Self::Inspiration => {
                Color::srgb(0.36, 0.68, 1.0)
            }
            Self::SwiftAffliction => Color::srgb(0.85, 0.42, 0.92),
            Self::MeleeSplash | Self::Ruthless => Color::srgb(0.95, 0.36, 0.32),
            Self::ViciousProjectiles | Self::AssassinsMark => Color::srgb(0.32, 0.90, 0.45),
            Self::ArcaneSurge => Color::srgb(0.36, 0.68, 1.0),
            // Trigger gems glow gold: they change how the skill is used, not just its numbers.
            Self::CastOnKill | Self::CastOnCrit | Self::CastWhenHit | Self::CastOnBossHit => {
                Color::srgb(1.0, 0.82, 0.25)
            }
            Self::Overcharge | Self::CullingStrike => Color::srgb(0.95, 0.36, 0.32),
            Self::LifeGainOnHit => Color::srgb(0.85, 0.42, 0.92),
            Self::Minefield | Self::ControlledDestruction => Color::srgb(0.36, 0.68, 1.0),
            Self::FasterProjectiles => Color::srgb(0.32, 0.90, 0.45),
        }
    }
}

pub(super) fn compatible(support: SupportKind, def: &AbilityDef) -> bool {
    let tags = ability_profile(def).tags;
    match support {
        SupportKind::Multistrike => tags.has(SkillTags::MELEE),
        SupportKind::MultiProjectile | SupportKind::Chain => tags.has(SkillTags::PROJECTILE),
        SupportKind::IncreasedArea => {
            tags.has(SkillTags::AOE | SkillTags::MELEE | SkillTags::SPELL)
        }
        SupportKind::FasterCasting => tags.has(SkillTags::SPELL),
        SupportKind::Ignite | SupportKind::Frostbite => !tags.has(SkillTags::DEFENSE),
        SupportKind::Empower | SupportKind::CritStrikes | SupportKind::LifeLeech => true,
        SupportKind::GreaterMultipleProjectiles | SupportKind::Fork => {
            tags.has(SkillTags::PROJECTILE)
        }
        SupportKind::ConcentratedEffect => tags.has(SkillTags::AOE),
        SupportKind::SpellEcho | SupportKind::ElementalFocus => tags.has(SkillTags::SPELL),
        SupportKind::Brutality => {
            ability_profile(def).school == DamageSchool::Physical && !tags.has(SkillTags::DEFENSE)
        }
        SupportKind::Inspiration => true,
        SupportKind::SwiftAffliction => tags.has(SkillTags::DURATION) || def.dot > 0.0,
        SupportKind::ViciousProjectiles => tags.has(SkillTags::PROJECTILE),
        SupportKind::MeleeSplash | SupportKind::Ruthless => tags.has(SkillTags::MELEE),
        SupportKind::ArcaneSurge => tags.has(SkillTags::SPELL),
        SupportKind::AssassinsMark => true,
        SupportKind::CastOnKill => tags.has(SkillTags::SPELL | SkillTags::AOE),
        SupportKind::CastOnCrit | SupportKind::CastOnBossHit => tags.has(SkillTags::SPELL),
        SupportKind::CastWhenHit => true,
        SupportKind::Overcharge | SupportKind::LifeGainOnHit => true,
        SupportKind::CullingStrike => !tags.has(SkillTags::DEFENSE),
        SupportKind::Minefield => matches!(def.kind, super::data::Kind::Ground),
        SupportKind::ControlledDestruction => tags.has(SkillTags::SPELL),
        SupportKind::FasterProjectiles => tags.has(SkillTags::PROJECTILE),
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SupportEffect {
    pub damage_mult: f32,
    pub speed_bonus: f32,
    pub extra_projectiles: u32,
    pub area_mult: f32,
    pub crit_bonus: f32,
    pub crit_mult_bonus: f32,
    pub double_hit_bonus: f32,
    pub extra_chains: u32,
    pub leech_frac: f32,
    pub fire_bonus: f32,
    pub frost_bonus: f32,
    pub burn: bool,
    pub chill: bool,
    /// Local mod: damage-over-time multiplier, and "this skill cannot crit".
    pub dot_mult: f32,
    pub no_crit: bool,
    /// Local mod (VISION 8.2): the event that fires this skill instead of its key.
    pub trigger: Option<Trigger>,
    pub cooldown_mult: f32,
    /// Kills non-bosses left at or under this share of life.
    pub cull: f32,
    pub life_on_hit: f32,
    /// Ground skills drop this many extra, smaller zones.
    pub extra_areas: u32,
}

impl Default for SupportEffect {
    fn default() -> Self {
        Self {
            damage_mult: 1.0,
            speed_bonus: 0.0,
            extra_projectiles: 0,
            area_mult: 1.0,
            crit_bonus: 0.0,
            crit_mult_bonus: 0.0,
            double_hit_bonus: 0.0,
            extra_chains: 0,
            leech_frac: 0.0,
            fire_bonus: 0.0,
            frost_bonus: 0.0,
            burn: false,
            chill: false,
            dot_mult: 1.0,
            no_crit: false,
            trigger: None,
            cooldown_mult: 1.0,
            cull: 0.0,
            life_on_hit: 0.0,
            extra_areas: 0,
        }
    }
}

// ---- Local mod (VISION 9.2): gem quality ----

/// The highest quality a support gem reaches.
pub(super) const MAX_QUALITY: u8 = 20;
/// Quality added by one polish at Smith Argus.
pub(super) const POLISH_STEP: u8 = 5;

/// "More" damage a support of quality `q` gives its linked skill: 0.5% per 1% quality (+10% at 20%).
pub(super) fn quality_bonus(q: u8) -> f32 {
    0.005 * f32::from(q.min(MAX_QUALITY))
}

/// The tooltip line for a gem's quality ("" at 0%).
pub(super) fn quality_text(q: u8) -> String {
    if q == 0 {
        String::new()
    } else {
        format!("Quality {q}%: {:.1}% more damage to the linked skill", quality_bonus(q) * 100.0)
    }
}

/// A dropped gem's quality: 0 to 4 on the first map, the ceiling rising one per tier to 10.
pub(super) fn drop_quality(rng: &mut super::Rng, tier: u32) -> u8 {
    let top = (4 + tier.saturating_sub(1)).min(10) as usize;
    rng.index(top + 1) as u8
}

/// What one polish (+5% quality) costs on a gem of quality `q`, or why it cannot be done.
pub(super) fn polish_cost(q: u8) -> Result<u32, &'static str> {
    if q >= MAX_QUALITY {
        Err("This gem is already at 20% quality.")
    } else {
        Ok(50 + 20 * u32::from(q))
    }
}

/// Fold the linked gems' quality into an effect from [`supports_apply`] (gems that do not fit
/// the skill give nothing, as in `supports_apply`).
pub(super) fn apply_quality(
    def: &AbilityDef,
    linked: &[Option<SupportKind>],
    quality: &[u8],
    out: &mut SupportEffect,
) {
    for (g, q) in linked.iter().zip(quality) {
        if let Some(g) = g {
            if compatible(*g, def) {
                out.damage_mult *= 1.0 + quality_bonus(*q);
            }
        }
    }
}

pub(super) fn supports_apply(def: &AbilityDef, linked: &[Option<SupportKind>]) -> SupportEffect {
    let mut out = SupportEffect::default();
    for g in linked.iter().flatten().copied() {
        if !compatible(g, def) {
            continue;
        }
        match g {
            SupportKind::Multistrike => {
                out.double_hit_bonus += 0.35;
                out.speed_bonus += 0.18;
                out.damage_mult *= 0.88;
            }
            SupportKind::MultiProjectile => {
                out.extra_projectiles += 3;
                out.damage_mult *= 0.85;
            }
            SupportKind::IncreasedArea => {
                out.area_mult += 0.38;
            }
            SupportKind::FasterCasting => {
                out.speed_bonus += 0.24;
            }
            SupportKind::Empower => {
                out.damage_mult *= 1.28;
            }
            SupportKind::CritStrikes => {
                out.crit_bonus += 0.14;
                out.crit_mult_bonus += 0.25;
            }
            SupportKind::Chain => {
                out.extra_chains += 1;
            }
            SupportKind::LifeLeech => {
                out.leech_frac += 0.025;
            }
            SupportKind::Ignite => {
                out.fire_bonus += 0.25;
                out.burn = true;
            }
            SupportKind::Frostbite => {
                out.frost_bonus += 0.25;
                out.chill = true;
            }
            SupportKind::GreaterMultipleProjectiles => {
                out.extra_projectiles += 5;
                out.damage_mult *= 0.70;
            }
            SupportKind::ConcentratedEffect => {
                out.area_mult = (out.area_mult - 0.30).max(0.4);
                out.damage_mult *= 1.40;
            }
            SupportKind::SpellEcho => {
                out.double_hit_bonus += 0.50;
                out.damage_mult *= 0.90;
            }
            SupportKind::Brutality => {
                out.damage_mult *= 1.40;
            }
            SupportKind::ElementalFocus => {
                out.damage_mult *= 1.35;
                out.no_crit = true;
            }
            SupportKind::Fork => {
                out.extra_chains += 2;
                out.extra_projectiles += 1;
                out.damage_mult *= 0.90;
            }
            SupportKind::Inspiration => {
                out.speed_bonus += 0.35;
                out.damage_mult *= 0.85;
            }
            SupportKind::SwiftAffliction => {
                out.dot_mult *= 1.60;
            }
            SupportKind::ViciousProjectiles => {
                out.damage_mult *= 1.30;
                out.dot_mult *= 1.30;
            }
            SupportKind::MeleeSplash => {
                out.area_mult += 0.50;
                out.damage_mult *= 0.90;
            }
            SupportKind::Ruthless => {
                out.double_hit_bonus += 0.20;
                out.crit_mult_bonus += 0.30;
            }
            SupportKind::ArcaneSurge => {
                out.speed_bonus += 0.15;
                out.damage_mult *= 1.15;
            }
            SupportKind::AssassinsMark => {
                out.crit_bonus += 0.20;
                out.crit_mult_bonus += 0.50;
                out.damage_mult *= 0.85;
            }
            // Two trigger gems on one skill: the first socketed wins, the second does nothing.
            SupportKind::CastOnKill if out.trigger.is_none() => {
                out.trigger = Some(Trigger::Kill);
                out.damage_mult *= 0.90;
            }
            SupportKind::CastOnCrit if out.trigger.is_none() => {
                out.trigger = Some(Trigger::Crit);
                out.damage_mult *= 0.80;
            }
            SupportKind::CastWhenHit if out.trigger.is_none() => {
                out.trigger = Some(Trigger::Hurt);
                out.damage_mult *= 1.15;
            }
            SupportKind::CastOnBossHit if out.trigger.is_none() => {
                out.trigger = Some(Trigger::BossHit);
                out.damage_mult *= 1.25;
            }
            SupportKind::CastOnKill
            | SupportKind::CastOnCrit
            | SupportKind::CastWhenHit
            | SupportKind::CastOnBossHit => {}
            SupportKind::Overcharge => {
                out.damage_mult *= 1.60;
                out.cooldown_mult *= 1.40;
            }
            SupportKind::CullingStrike => {
                out.cull = out.cull.max(0.10);
            }
            SupportKind::LifeGainOnHit => {
                out.life_on_hit += 4.0;
            }
            SupportKind::Minefield => {
                out.extra_areas += 2;
            }
            SupportKind::ControlledDestruction => {
                out.damage_mult *= 1.30;
                out.crit_bonus -= 0.10;
            }
            SupportKind::FasterProjectiles => {
                out.speed_bonus += 0.20;
                out.damage_mult *= 1.10;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::data::ability;

    #[test]
    fn support_gem_compatibility() {
        let cleave = ability("cleave");
        let fireball = ability("fireball");
        let shot = ability("arcane_shot");
        assert!(compatible(SupportKind::Multistrike, cleave));
        assert!(!compatible(SupportKind::Multistrike, fireball));
        assert!(compatible(SupportKind::MultiProjectile, fireball));
        assert!(compatible(SupportKind::MultiProjectile, shot));
        assert!(!compatible(SupportKind::MultiProjectile, cleave));
    }

    #[test]
    fn first_trigger_gem_wins() {
        let def = crate::survivors::data::ABILITIES
            .iter()
            .find(|a| compatible(SupportKind::CastOnCrit, a) && compatible(SupportKind::CastOnKill, a))
            .expect("a spell that takes both triggers");
        let s = supports_apply(def, &[Some(SupportKind::CastOnCrit), Some(SupportKind::CastOnKill)]);
        assert_eq!(s.trigger, Some(Trigger::Crit));
        assert!((s.damage_mult - 0.80).abs() < 1e-4, "only the winning trigger's price");
        let none = supports_apply(def, &[Some(SupportKind::Empower)]);
        assert_eq!(none.trigger, None);
    }

    #[test]
    fn trigger_bits_are_distinct() {
        let all = [Trigger::Kill, Trigger::Crit, Trigger::Hurt, Trigger::BossHit];
        let mut seen = 0u8;
        for t in all {
            assert_eq!(seen & t.bit(), 0);
            seen |= t.bit();
            assert!(t.icd() > 0.0);
        }
    }

    #[test]
    fn quality_is_a_small_steady_upgrade() {
        assert_eq!(quality_bonus(0), 0.0);
        assert!((quality_bonus(20) - 0.10).abs() < 1e-6);
        assert!((quality_bonus(99) - 0.10).abs() < 1e-6, "capped at 20%");
        assert!(polish_cost(20).is_err());
        assert!(polish_cost(15).unwrap() > polish_cost(0).unwrap());
        let mut rng = super::super::Rng::default();
        for _ in 0..200 {
            assert!(drop_quality(&mut rng, 1) <= 4);
            assert!(drop_quality(&mut rng, 30) <= 10);
        }
        let def = crate::survivors::data::CLASSES
            .iter()
            .flat_map(|c| c.pool.iter())
            .map(|k| crate::survivors::data::ability(k))
            .find(|d| compatible(SupportKind::Empower, d))
            .expect("Empower fits some skill");
        let linked = [Some(SupportKind::Empower), None, None];
        let mut fx = supports_apply(def, &linked);
        let base = fx.damage_mult;
        apply_quality(def, &linked, &[20, 0, 0], &mut fx);
        assert!((fx.damage_mult / base - 1.10).abs() < 1e-4);
    }

    #[test]
    fn every_gem_supports_some_skill() {
        for &g in ALL_SUPPORTS {
            assert!(
                crate::survivors::data::ABILITIES.iter().any(|a| compatible(g, a)),
                "{} supports nothing",
                g.name()
            );
        }
    }

    #[test]
    fn support_gem_aggregation() {
        let fireball = ability("fireball");
        let fx = supports_apply(
            fireball,
            &[
                Some(SupportKind::MultiProjectile),
                Some(SupportKind::Empower),
            ],
        );
        assert_eq!(fx.extra_projectiles, 3);
        assert!((fx.damage_mult - 0.85 * 1.28).abs() < 0.001);
    }
}
