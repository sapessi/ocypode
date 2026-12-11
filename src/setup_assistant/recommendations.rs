use std::collections::HashMap;

use super::FindingType;
use crate::telemetry::{AdjustableSetting, CarSettings, GameSource};

/// Categories of car setup parameters that can be adjusted.
///
/// Setup changes are organized by category to help drivers understand
/// which systems they're modifying and to group related adjustments.
///
/// # Requirements
///
/// Supports Requirement 4.4: Organize recommendations by setup category
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SetupCategory {
    /// Aerodynamic adjustments (wings, ride height, splitter)
    Aerodynamics,
    /// Spring rates and ride height
    Suspension,
    /// Anti-roll bar stiffness
    AntiRollBar,
    /// Damper settings (bump, rebound, fast, slow)
    Dampers,
    /// Brake bias and pressure
    Brakes,
    /// Differential settings (preload, locking)
    Drivetrain,
    /// Electronic aids (TC, ABS)
    Electronics,
    /// Wheel alignment (camber, toe, caster)
    Alignment,
    /// Tire pressure and brake duct settings
    TireManagement,
}

impl std::fmt::Display for SetupCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SetupCategory::Aerodynamics => write!(f, "Aero"),
            SetupCategory::Suspension => write!(f, "Suspension"),
            SetupCategory::AntiRollBar => write!(f, "Antirollbar"),
            SetupCategory::Dampers => write!(f, "Dampers"),
            SetupCategory::Brakes => write!(f, "Brakes"),
            SetupCategory::Drivetrain => write!(f, "Drivetrain"),
            SetupCategory::Electronics => write!(f, "Electronics"),
            SetupCategory::Alignment => write!(f, "Alignment"),
            SetupCategory::TireManagement => write!(f, "Tire Mgmt"),
        }
    }
}

/// A game-agnostic setup parameter.
///
/// Recommendations are written once against these concepts. A [`SetupProfile`]
/// then translates each parameter into the name used by a specific game's
/// garage screen, or drops it when the game doesn't expose that adjustment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetupParameter {
    FrontAntiRollBar,
    RearAntiRollBar,
    AntiRollBars,
    FrontSprings,
    RearSprings,
    Springs,
    /// Heave / third springs (prototypes only)
    HeaveSprings,
    FrontRideHeight,
    RearRideHeight,
    RideHeight,
    /// Bump stops (ACC) / packers (LMU)
    BumpStops,
    FrontSlowBump,
    RearSlowBump,
    FrontSlowRebound,
    RearSlowRebound,
    RearFastBump,
    FastBump,
    FrontToe,
    Toe,
    FrontCamber,
    RearCamber,
    BrakeBias,
    /// Dynamic brake bias shift as pedal pressure is released (LMU Hypercars)
    BrakeMigration,
    BrakePressure,
    BrakeDucts,
    DiffPreload,
    /// On-power differential locking (clutch-pack power ramp)
    DiffPowerLock,
    /// Front downforce device (splitter / front wing)
    FrontAero,
    RearWing,
    TractionControl,
}

impl SetupParameter {
    /// The setup category this parameter belongs to.
    pub fn category(self) -> SetupCategory {
        use SetupParameter as P;
        match self {
            P::FrontAntiRollBar | P::RearAntiRollBar | P::AntiRollBars => {
                SetupCategory::AntiRollBar
            }
            P::FrontSprings
            | P::RearSprings
            | P::Springs
            | P::HeaveSprings
            | P::RideHeight
            | P::BumpStops => SetupCategory::Suspension,
            P::FrontRideHeight | P::RearRideHeight | P::FrontAero | P::RearWing => {
                SetupCategory::Aerodynamics
            }
            P::FrontSlowBump
            | P::RearSlowBump
            | P::FrontSlowRebound
            | P::RearSlowRebound
            | P::RearFastBump
            | P::FastBump => SetupCategory::Dampers,
            P::FrontToe | P::Toe | P::FrontCamber | P::RearCamber => SetupCategory::Alignment,
            P::BrakeBias | P::BrakeMigration | P::BrakePressure => SetupCategory::Brakes,
            P::BrakeDucts => SetupCategory::TireManagement,
            P::DiffPreload | P::DiffPowerLock => SetupCategory::Drivetrain,
            P::TractionControl => SetupCategory::Electronics,
        }
    }

    /// Default display name, used when a game doesn't override it.
    fn generic_name(self) -> &'static str {
        use SetupParameter as P;
        match self {
            P::FrontAntiRollBar => "Front Antirollbar",
            P::RearAntiRollBar => "Rear Antirollbar",
            P::AntiRollBars => "Antirollbars",
            P::FrontSprings => "Front Springs",
            P::RearSprings => "Rear Springs",
            P::Springs => "Springs",
            P::HeaveSprings => "Heave Springs",
            P::FrontRideHeight => "Front Ride Height",
            P::RearRideHeight => "Rear Ride Height",
            P::RideHeight => "Ride Height",
            P::BumpStops => "Bump Stops",
            P::FrontSlowBump => "Front Slow Bump",
            P::RearSlowBump => "Rear Slow Bump",
            P::FrontSlowRebound => "Front Slow Rebound",
            P::RearSlowRebound => "Rear Slow Rebound",
            P::RearFastBump => "Rear Fast Bump",
            P::FastBump => "Fast Bump",
            P::FrontToe => "Front Toe",
            P::Toe => "Toe",
            P::FrontCamber => "Front Camber",
            P::RearCamber => "Rear Camber",
            P::BrakeBias => "Brake Bias",
            P::BrakeMigration => "Brake Migration",
            P::BrakePressure => "Brake Pressure",
            P::BrakeDucts => "Brake Ducts",
            P::DiffPreload => "Differential Preload",
            P::DiffPowerLock => "Differential Locking",
            P::FrontAero => "Splitter / Front Wing",
            P::RearWing => "Rear Wing",
            P::TractionControl => "Traction Control",
        }
    }
}

/// Game-specific vocabulary and availability for setup parameters.
///
/// The handling advice (which direction to move a setting) is shared between
/// games; what differs is what each garage calls the setting, how it is
/// displayed, and whether it is adjustable at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SetupProfile {
    /// Generic naming (used for iRacing, whose setup options vary per car,
    /// and before the game is known)
    #[default]
    Generic,
    /// Assetto Corsa Competizione (GT3/GT4)
    Acc,
    /// Le Mans Ultimate (Hypercar, LMP2, LMP3, LMGT3)
    Lmu,
}

impl From<GameSource> for SetupProfile {
    fn from(game: GameSource) -> Self {
        match game {
            GameSource::ACC => SetupProfile::Acc,
            GameSource::LMU => SetupProfile::Lmu,
            GameSource::IRacing => SetupProfile::Generic,
        }
    }
}

impl std::fmt::Display for SetupProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SetupProfile::Generic => write!(f, "Generic"),
            SetupProfile::Acc => write!(f, "ACC"),
            SetupProfile::Lmu => write!(f, "LMU"),
        }
    }
}

/// How a game presents a setup parameter.
struct ParameterLabel {
    name: &'static str,
    /// Game-specific hint appended to the recommendation description
    note: Option<&'static str>,
}

const fn label(name: &'static str) -> Option<ParameterLabel> {
    Some(ParameterLabel { name, note: None })
}

const fn label_with_note(name: &'static str, note: &'static str) -> Option<ParameterLabel> {
    Some(ParameterLabel {
        name,
        note: Some(note),
    })
}

impl SetupProfile {
    /// Translate a parameter into this game's garage vocabulary.
    ///
    /// Returns `None` when the game doesn't let the driver adjust it.
    fn label(self, parameter: SetupParameter) -> Option<ParameterLabel> {
        use SetupParameter as P;
        use SetupProfile::{Acc, Lmu};
        match (self, parameter) {
            // ACC: GT3/GT4 cars have no heave springs or brake migration, and
            // the differential only exposes preload (locking is homologated).
            (Acc, P::HeaveSprings | P::BrakeMigration | P::DiffPowerLock) => None,
            // ACC calls slow dampers plain "Bump"/"Rebound".
            (Acc, P::FrontSlowBump) => label("Front Bump"),
            (Acc, P::RearSlowBump) => label("Rear Bump"),
            (Acc, P::FrontSlowRebound) => label("Front Rebound"),
            (Acc, P::RearSlowRebound) => label("Rear Rebound"),
            (Acc, P::BumpStops) => label_with_note(
                "Bumpstop Rate",
                "keep Bumpstop Range as small as the track allows",
            ),
            (Acc, P::FrontAero) => label_with_note("Splitter", "not adjustable on every car"),
            (Acc, P::TractionControl) => label("Traction Control (TC1)"),
            (Acc, P::DiffPreload) => label_with_note(
                "Differential Preload",
                "the only adjustable differential setting in ACC",
            ),

            // LMU (rFactor 2 based garage)
            // There is no free front-aero adjuster; front downforce comes from rake.
            (Lmu, P::FrontAero) => None,
            (Lmu, P::FrontAntiRollBar) => label("Front Anti-Sway Bar"),
            (Lmu, P::RearAntiRollBar) => label("Rear Anti-Sway Bar"),
            (Lmu, P::AntiRollBars) => label("Anti-Sway Bars"),
            (Lmu, P::FrontToe) => label_with_note("Front Toe In", "negative values are toe-out"),
            (Lmu, P::Toe) => label_with_note("Toe In", "move further away from zero"),
            (Lmu, P::HeaveSprings) => label_with_note(
                "Third Springs",
                "Hypercar/LMP3 only; also consider third-spring packers",
            ),
            (Lmu, P::BumpStops) => {
                label_with_note("Packers", "more packer thickness limits suspension travel")
            }
            (Lmu, P::BrakeBias) => {
                label_with_note("Brake Bias", "shown as a front:rear split, e.g. 54:46")
            }
            (Lmu, P::BrakeMigration) => label_with_note(
                "Brake Migration",
                "Hypercar only; shifts bias rearward as you release the pedal",
            ),
            (Lmu, P::BrakeDucts) => {
                label_with_note("Brake Ducts", "set as tape-up: Open, 25%, 50%, 75% closed")
            }
            (Lmu, P::DiffPreload) => {
                label_with_note("Differential Preload", "non-adjustable on some LMGT3 cars")
            }
            (Lmu, P::DiffPowerLock) => label_with_note(
                "Differential Power",
                "Hypercar/LMP2 only; on LMP2 ramp diffs a lower ramp angle means more locking",
            ),
            (Lmu, P::TractionControl) => label_with_note(
                "Traction Control (TC)",
                "TC Slip and TC Cut maps fine-tune how it intervenes",
            ),

            _ => label(parameter.generic_name()),
        }
    }

    /// Translate an adjustment wording into this game's vocabulary.
    fn adjustment(self, parameter: SetupParameter, adjustment: &'static str) -> &'static str {
        use SetupParameter as P;
        match (self, parameter, adjustment) {
            // LMU labels toe as "Toe In": toe-out means a lower (more negative) value.
            (SetupProfile::Lmu, P::FrontToe, "Increase Toe Out") => "Reduce (more toe-out)",
            (SetupProfile::Lmu, P::BumpStops, "Stiffen") => "Increase",
            _ => adjustment,
        }
    }

    /// Recommendations that only apply to this game, replacing adjustments
    /// that the game doesn't offer.
    fn extra_specs(self, finding_type: &FindingType) -> &'static [RecSpec] {
        use SetupParameter as P;
        match (self, finding_type) {
            // LMU has no splitter/front wing adjustment: shift aero balance with rake.
            (SetupProfile::Lmu, FindingType::MidCornerUndersteer) => {
                const R: &[RecSpec] = &[rec(
                    P::FrontRideHeight,
                    "Reduce",
                    3,
                    "More rake moves the aero balance forward for more front grip at apex",
                )];
                R
            }
            _ => &[],
        }
    }
}

/// What the car currently has for a setup parameter, from live telemetry.
enum CurrentSetting {
    /// The game doesn't report this parameter
    Unknown,
    /// The car doesn't have this driver aid / in-car adjustment
    Unavailable,
    /// Current position, ready to display
    Value(String),
}

impl CurrentSetting {
    fn of(settings: Option<&CarSettings>, parameter: SetupParameter) -> Self {
        use SetupParameter as P;
        let Some(settings) = settings else {
            return Self::Unknown;
        };
        // Driver aids missing from the car (e.g. no ABS or brake migration on some classes)
        // mean the recommendation doesn't apply. Anti-roll bars only report the in-car
        // adjuster, so a car without one may still adjust them in the garage: never hide them.
        let (setting, hide_if_unavailable) = match parameter {
            P::TractionControl => (settings.tc, true),
            P::BrakeMigration => (settings.brake_migration, true),
            P::FrontAntiRollBar => (settings.front_anti_roll_bar, false),
            P::RearAntiRollBar => (settings.rear_anti_roll_bar, false),
            P::BrakeBias => {
                return settings
                    .front_brake_bias_pct
                    .map_or(Self::Unknown, |front| {
                        Self::Value(format!("{:.1}% front", front * 100.0))
                    });
            }
            _ => return Self::Unknown,
        };
        match setting {
            None => Self::Unknown,
            Some(s) if !s.is_available() => {
                if hide_if_unavailable {
                    Self::Unavailable
                } else {
                    Self::Unknown
                }
            }
            Some(AdjustableSetting { value, max }) => Self::Value(match max {
                Some(max) => format!("{value}/{max}"),
                None => value.to_string(),
            }),
        }
    }
}

/// A game-agnostic recommendation entry.
struct RecSpec {
    parameter: SetupParameter,
    adjustment: &'static str,
    priority: u8,
    description: &'static str,
}

const fn rec(
    parameter: SetupParameter,
    adjustment: &'static str,
    priority: u8,
    description: &'static str,
) -> RecSpec {
    RecSpec {
        parameter,
        adjustment,
        priority,
        description,
    }
}

/// The shared recommendation table, based on the setup guide methodology
/// (see docs/ACC_SETUP_GUIDE.md). Priorities: 5 = highest impact/easiest.
fn base_specs(finding_type: &FindingType) -> &'static [RecSpec] {
    use SetupParameter as P;
    match finding_type {
        // Requirements 6.2, 6.3, 6.4, 6.5
        FindingType::CornerEntryUndersteer => {
            const R: &[RecSpec] = &[
                rec(
                    P::FrontAntiRollBar,
                    "Soften",
                    5,
                    "Softer front anti-roll bar allows more front grip during corner entry",
                ),
                rec(
                    P::BrakeBias,
                    "Move Rearward",
                    4,
                    "Moving brake bias rearward reduces front tire load during braking",
                ),
                rec(
                    P::FrontSprings,
                    "Soften",
                    4,
                    "Softer front springs improve mechanical grip during turn-in",
                ),
                rec(
                    P::FrontRideHeight,
                    "Reduce",
                    3,
                    "Lowering front ride height increases front downforce and grip",
                ),
                rec(
                    P::RearSprings,
                    "Stiffen",
                    3,
                    "Stiffer rear springs reduce rear grip, shifting balance forward",
                ),
                rec(
                    P::RearRideHeight,
                    "Increase",
                    3,
                    "Raising rear ride height reduces rear downforce, shifting balance forward",
                ),
                rec(
                    P::BrakeMigration,
                    "Increase",
                    2,
                    "More migration moves bias rearward while trail braking, helping rotation",
                ),
                rec(
                    P::FrontSlowBump,
                    "Soften",
                    2,
                    "Softer front bump damping allows weight transfer to front tires",
                ),
                rec(
                    P::RearSlowRebound,
                    "Stiffen",
                    2,
                    "Stiffer rear rebound keeps weight on front tires longer",
                ),
                rec(
                    P::FrontToe,
                    "Increase Toe Out",
                    2,
                    "Toe out improves turn-in response and front grip",
                ),
            ];
            R
        }
        // Requirements 11.3, 11.4, 11.5
        FindingType::CornerEntryOversteer => {
            const R: &[RecSpec] = &[
                rec(
                    P::BrakeBias,
                    "Move Forward",
                    5,
                    "Moving brake bias forward increases rear stability under braking",
                ),
                rec(
                    P::DiffPreload,
                    "Increase",
                    4,
                    "Higher preload locks differential on coast, stabilizing rear",
                ),
                rec(
                    P::RearSprings,
                    "Soften",
                    4,
                    "Softer rear springs improve rear mechanical grip",
                ),
                rec(
                    P::FrontAntiRollBar,
                    "Stiffen",
                    3,
                    "Stiffer front anti-roll bar reduces front grip",
                ),
                rec(
                    P::RearRideHeight,
                    "Reduce",
                    3,
                    "Lowering rear ride height increases rear downforce and stability",
                ),
                rec(
                    P::FrontSprings,
                    "Stiffen",
                    3,
                    "Stiffer front springs reduce front grip during turn-in",
                ),
                rec(
                    P::BrakeMigration,
                    "Reduce",
                    3,
                    "Less migration keeps bias forward while trail braking, calming the rear",
                ),
                rec(
                    P::FrontRideHeight,
                    "Increase",
                    2,
                    "Raising front ride height reduces front downforce",
                ),
                rec(
                    P::FrontSlowBump,
                    "Stiffen",
                    2,
                    "Stiffer front bump reduces weight transfer to front",
                ),
                rec(
                    P::RearSlowRebound,
                    "Soften",
                    2,
                    "Softer rear rebound allows rear to settle faster",
                ),
            ];
            R
        }
        FindingType::CornerEntryInstability => {
            const R: &[RecSpec] = &[
                rec(
                    P::BrakeBias,
                    "Move Forward",
                    5,
                    "Forward brake bias stabilizes the rear under braking",
                ),
                rec(
                    P::DiffPreload,
                    "Increase",
                    4,
                    "Higher preload provides more predictable rear behavior",
                ),
                rec(
                    P::FrontSprings,
                    "Stiffen",
                    4,
                    "Stiffer front springs reduce pitch and improve stability",
                ),
            ];
            R
        }
        // Requirements 12.3, 12.4
        FindingType::MidCornerUndersteer => {
            const R: &[RecSpec] = &[
                rec(
                    P::FrontAntiRollBar,
                    "Soften",
                    5,
                    "Softer front anti-roll bar allows more front grip mid-corner",
                ),
                rec(
                    P::FrontSprings,
                    "Soften",
                    4,
                    "Softer front springs improve mechanical grip",
                ),
                rec(
                    P::RearAntiRollBar,
                    "Stiffen",
                    4,
                    "Stiffer rear anti-roll bar reduces rear grip, shifting balance forward",
                ),
                rec(
                    P::FrontAero,
                    "Increase",
                    3,
                    "More front aero increases front downforce at apex",
                ),
                rec(
                    P::RearSprings,
                    "Stiffen",
                    3,
                    "Stiffer rear springs reduce rear grip",
                ),
                rec(
                    P::FrontCamber,
                    "Increase Negative",
                    3,
                    "More negative camber improves front tire contact patch mid-corner",
                ),
            ];
            R
        }
        // Requirement 12.5
        FindingType::MidCornerOversteer => {
            const R: &[RecSpec] = &[
                rec(
                    P::RearAntiRollBar,
                    "Soften",
                    5,
                    "Softer rear anti-roll bar allows more rear grip mid-corner",
                ),
                rec(
                    P::RearSprings,
                    "Soften",
                    4,
                    "Softer rear springs improve rear mechanical grip",
                ),
                rec(
                    P::FrontAntiRollBar,
                    "Stiffen",
                    4,
                    "Stiffer front anti-roll bar reduces front grip",
                ),
                rec(
                    P::RearWing,
                    "Increase",
                    3,
                    "More rear wing increases rear downforce and stability",
                ),
                rec(
                    P::FrontSprings,
                    "Stiffen",
                    3,
                    "Stiffer front springs reduce front grip",
                ),
                rec(
                    P::RearCamber,
                    "Increase Negative",
                    3,
                    "More negative camber improves rear tire contact patch",
                ),
            ];
            R
        }
        // Requirements 7.3, 7.4
        FindingType::CornerExitUndersteer => {
            const R: &[RecSpec] = &[
                rec(
                    P::DiffPreload,
                    "Increase",
                    5,
                    "Higher preload helps rotate the car on power",
                ),
                rec(
                    P::DiffPowerLock,
                    "Increase",
                    4,
                    "More locking helps transfer power and rotate the car",
                ),
                rec(
                    P::FrontSprings,
                    "Soften",
                    4,
                    "Softer front springs improve front grip on exit",
                ),
                rec(
                    P::RearSprings,
                    "Stiffen",
                    3,
                    "Stiffer rear springs reduce rear grip, helping rotation",
                ),
                rec(
                    P::RearSlowBump,
                    "Stiffen",
                    2,
                    "Stiffer rear slow bump reduces rear squat on acceleration",
                ),
                rec(
                    P::FrontSlowRebound,
                    "Soften",
                    2,
                    "Softer front slow rebound allows front to settle faster",
                ),
            ];
            R
        }
        // Requirements 8.2, 8.3, 8.4, 8.5
        FindingType::CornerExitPowerOversteer => {
            const R: &[RecSpec] = &[
                rec(
                    P::TractionControl,
                    "Increase",
                    5,
                    "Higher TC cuts power to prevent wheelspin",
                ),
                rec(
                    P::DiffPreload,
                    "Reduce",
                    4,
                    "Lower preload allows more rear slip, reducing wheelspin",
                ),
                rec(
                    P::DiffPowerLock,
                    "Reduce",
                    4,
                    "Less locking allows wheels to spin independently, improving traction",
                ),
                rec(
                    P::RearSprings,
                    "Soften",
                    4,
                    "Softer rear springs improve rear mechanical grip",
                ),
                rec(
                    P::RearWing,
                    "Increase",
                    3,
                    "More rear wing increases rear downforce at high speeds",
                ),
                rec(
                    P::FrontSprings,
                    "Stiffen",
                    3,
                    "Stiffer front springs reduce front grip, stabilizing rear",
                ),
                rec(
                    P::RearSlowBump,
                    "Soften",
                    2,
                    "Softer rear slow bump allows rear to settle and grip",
                ),
                rec(
                    P::FrontSlowRebound,
                    "Stiffen",
                    2,
                    "Stiffer front slow rebound keeps weight on rear tires",
                ),
            ];
            R
        }
        FindingType::CornerExitSnapOversteer => {
            const R: &[RecSpec] = &[
                rec(
                    P::RearAntiRollBar,
                    "Soften",
                    5,
                    "Softer rear anti-roll bar allows more rear compliance",
                ),
                rec(
                    P::RearSprings,
                    "Soften",
                    4,
                    "Softer rear springs prevent sudden rear grip loss",
                ),
                rec(
                    P::RearFastBump,
                    "Soften",
                    2,
                    "Softer rear fast bump prevents sudden compression",
                ),
            ];
            R
        }
        // Requirement 13.4
        FindingType::FrontBrakeLock => {
            const R: &[RecSpec] = &[
                rec(
                    P::BrakeBias,
                    "Move Rearward",
                    5,
                    "Moving brake bias rearward reduces front brake force",
                ),
                rec(
                    P::BrakePressure,
                    "Reduce",
                    4,
                    "Lower brake pressure reduces overall braking force",
                ),
            ];
            R
        }
        // Requirement 13.5
        FindingType::RearBrakeLock => {
            const R: &[RecSpec] = &[
                rec(
                    P::BrakeBias,
                    "Move Forward",
                    5,
                    "Moving brake bias forward reduces rear brake force",
                ),
                rec(
                    P::BrakeMigration,
                    "Reduce",
                    4,
                    "Less migration stops bias drifting rearward as you release the brake",
                ),
            ];
            R
        }
        FindingType::BrakingInstability => {
            const R: &[RecSpec] = &[
                rec(
                    P::FrontSprings,
                    "Stiffen",
                    4,
                    "Stiffer front springs reduce brake dive",
                ),
                rec(
                    P::RearRideHeight,
                    "Reduce",
                    3,
                    "Lower rear ride height increases rear stability under braking",
                ),
                rec(
                    P::FrontSlowBump,
                    "Stiffen",
                    2,
                    "Stiffer front bump controls weight transfer under braking",
                ),
            ];
            R
        }
        // Requirements 14.3, 14.4
        FindingType::TireOverheating => {
            const R: &[RecSpec] = &[
                rec(
                    P::BrakeDucts,
                    "Open",
                    5,
                    "Opening brake ducts cools the brakes and, through the rims, the tires",
                ),
                rec(
                    P::AntiRollBars,
                    "Soften",
                    4,
                    "Softer anti-roll bars reduce tire stress",
                ),
                rec(
                    P::Springs,
                    "Soften",
                    4,
                    "Softer suspension reduces energy transfer to tires",
                ),
            ];
            R
        }
        // Requirement 14.5
        FindingType::TireCold => {
            const R: &[RecSpec] = &[
                rec(
                    P::BrakeDucts,
                    "Close",
                    5,
                    "Closing brake ducts retains brake heat, which warms the tires",
                ),
                rec(
                    P::Springs,
                    "Stiffen",
                    4,
                    "Stiffer suspension generates more tire heat",
                ),
                rec(
                    P::Toe,
                    "Increase",
                    2,
                    "More toe generates friction heat in tires",
                ),
            ];
            R
        }
        // Requirements 15.3, 15.4, 15.5
        FindingType::BottomingOut => {
            const R: &[RecSpec] = &[
                rec(
                    P::RideHeight,
                    "Increase",
                    5,
                    "Higher ride height prevents suspension bottoming",
                ),
                rec(
                    P::Springs,
                    "Stiffen",
                    4,
                    "Stiffer springs resist compression over bumps",
                ),
                rec(
                    P::BumpStops,
                    "Stiffen",
                    3,
                    "Limiting travel at the bump stops keeps the floor off the track",
                ),
                rec(
                    P::HeaveSprings,
                    "Stiffen",
                    3,
                    "Stiffer heave springs hold the aero platform up at high speed",
                ),
                rec(
                    P::FastBump,
                    "Stiffen",
                    2,
                    "Stiffer fast bump damping controls compression on impacts",
                ),
            ];
            R
        }
        FindingType::ExcessiveTrailbraking => {
            const R: &[RecSpec] = &[
                rec(
                    P::BrakeBias,
                    "Move Forward",
                    5,
                    "Forward brake bias reduces rear instability during trail braking",
                ),
                rec(
                    P::DiffPreload,
                    "Increase",
                    4,
                    "Higher preload stabilizes rear during coast",
                ),
                rec(
                    P::RearSprings,
                    "Soften",
                    4,
                    "Softer rear springs improve rear stability",
                ),
                rec(
                    P::BrakeMigration,
                    "Reduce",
                    3,
                    "Less migration keeps bias forward as you trail off the brake",
                ),
            ];
            R
        }
    }
}

/// A specific setup change recommendation.
///
/// Each recommendation describes a single parameter adjustment that can
/// help address a detected handling issue.
///
/// # Requirements
///
/// Supports Requirements 4.2, 4.3:
/// - Shows parameter name, adjustment direction, and description
/// - Contains all required fields for display
#[derive(Debug, Clone)]
pub struct SetupRecommendation {
    /// The category this recommendation belongs to
    pub category: SetupCategory,
    /// The name of the parameter to adjust (e.g., "Front Ride Height")
    pub parameter: String,
    /// The direction of adjustment (e.g., "Reduce", "Increase", "Soften")
    pub adjustment: String,
    /// Explanation of why this adjustment helps
    pub description: String,
    /// Priority level (1-5, where 5 is highest priority)
    pub priority: u8,
}

/// A processed recommendation with conflict information.
#[derive(Debug, Clone)]
pub struct ProcessedRecommendation {
    /// The original recommendation
    pub recommendation: SetupRecommendation,
    /// Conflicting recommendations (if any)
    pub conflicts: Vec<SetupRecommendation>,
    /// Whether this recommendation conflicts with others
    pub has_conflict: bool,
}

/// Engine that maps findings to game-specific setup recommendations.
///
/// # Requirements
///
/// Supports Requirements 4.1, 4.2, 4.3, 4.4:
/// - Maps findings to appropriate setup recommendations
/// - Provides all applicable setup changes for each issue type
/// - Organizes recommendations by category
/// - Returns complete recommendation data with descriptions
pub struct RecommendationEngine;

impl RecommendationEngine {
    /// Create a new RecommendationEngine.
    pub fn new() -> Self {
        Self
    }

    /// Get recommendations for a finding type, expressed in the given game's
    /// setup vocabulary. Parameters the game doesn't expose are omitted.
    ///
    /// When the car's current settings are known, recommendations show the current
    /// value and driver aids the car doesn't have are omitted.
    ///
    /// # Requirements
    ///
    /// Implements Requirement 4.1: Retrieve recommendations for findings
    pub fn get_recommendations(
        &self,
        finding_type: &FindingType,
        profile: SetupProfile,
        car_settings: Option<&CarSettings>,
    ) -> Vec<SetupRecommendation> {
        base_specs(finding_type)
            .iter()
            .chain(profile.extra_specs(finding_type))
            .filter_map(|spec| {
                let label = profile.label(spec.parameter)?;
                let mut description = match label.note {
                    Some(note) => format!("{} ({})", spec.description, note),
                    None => spec.description.to_string(),
                };
                match CurrentSetting::of(car_settings, spec.parameter) {
                    CurrentSetting::Unavailable => return None,
                    CurrentSetting::Value(current) => {
                        description.push_str(&format!(". Currently {current}"))
                    }
                    CurrentSetting::Unknown => {}
                }
                Some(SetupRecommendation {
                    category: spec.parameter.category(),
                    parameter: label.name.to_string(),
                    adjustment: profile
                        .adjustment(spec.parameter, spec.adjustment)
                        .to_string(),
                    description,
                    priority: spec.priority,
                })
            })
            .collect()
    }

    /// Process and prioritize recommendations, detecting conflicts.
    ///
    /// Takes a list of recommendations from multiple confirmed findings and:
    /// - Sorts by priority (highest first)
    /// - Detects conflicting adjustments to the same parameter
    /// - Returns processed recommendations with conflict information
    ///
    /// # Arguments
    /// * `recommendations` - Raw recommendations from confirmed findings
    ///
    /// # Returns
    /// Vector of processed recommendations, sorted by priority with conflicts identified
    pub fn process_recommendations(
        &self,
        recommendations: Vec<SetupRecommendation>,
    ) -> Vec<ProcessedRecommendation> {
        // Group recommendations by parameter
        let mut by_parameter: HashMap<String, Vec<SetupRecommendation>> = HashMap::new();
        for rec in recommendations {
            by_parameter
                .entry(rec.parameter.clone())
                .or_default()
                .push(rec);
        }

        let mut processed = Vec::new();

        // Process each parameter group
        for (_, mut recs) in by_parameter {
            if recs.len() == 1 {
                // No conflicts for this parameter
                let rec = recs.pop().unwrap();
                processed.push(ProcessedRecommendation {
                    recommendation: rec,
                    conflicts: Vec::new(),
                    has_conflict: false,
                });
            } else {
                // Multiple recommendations for same parameter - check for conflicts
                let conflicts = Self::detect_conflicts(&recs);

                if conflicts.is_empty() {
                    // Same adjustment direction - take highest priority
                    recs.sort_by_key(|r| std::cmp::Reverse(r.priority));
                    let rec = recs.remove(0);
                    processed.push(ProcessedRecommendation {
                        recommendation: rec,
                        conflicts: Vec::new(),
                        has_conflict: false,
                    });
                } else {
                    // Conflicting adjustments - include all with conflict markers
                    recs.sort_by_key(|r| std::cmp::Reverse(r.priority));
                    for rec in recs {
                        let other_conflicts: Vec<_> = conflicts
                            .iter()
                            .filter(|c| c.adjustment != rec.adjustment)
                            .cloned()
                            .collect();

                        processed.push(ProcessedRecommendation {
                            recommendation: rec,
                            conflicts: other_conflicts,
                            has_conflict: true,
                        });
                    }
                }
            }
        }

        // Sort by priority (highest first), then by parameter name for stable ordering
        processed.sort_by(|a, b| {
            b.recommendation
                .priority
                .cmp(&a.recommendation.priority)
                .then_with(|| a.recommendation.parameter.cmp(&b.recommendation.parameter))
        });

        processed
    }

    /// Detect conflicting adjustments within a group of recommendations.
    ///
    /// Returns recommendations that have conflicting adjustment directions.
    fn detect_conflicts(recs: &[SetupRecommendation]) -> Vec<SetupRecommendation> {
        let mut conflicts = Vec::new();

        // Check if adjustments are in opposite directions
        for i in 0..recs.len() {
            for j in (i + 1)..recs.len() {
                if Self::is_conflicting(&recs[i].adjustment, &recs[j].adjustment) {
                    if !conflicts.iter().any(|c: &SetupRecommendation| {
                        c.parameter == recs[i].parameter && c.adjustment == recs[i].adjustment
                    }) {
                        conflicts.push(recs[i].clone());
                    }
                    if !conflicts.iter().any(|c: &SetupRecommendation| {
                        c.parameter == recs[j].parameter && c.adjustment == recs[j].adjustment
                    }) {
                        conflicts.push(recs[j].clone());
                    }
                }
            }
        }

        conflicts
    }

    /// Check if two adjustment directions conflict.
    fn is_conflicting(adj1: &str, adj2: &str) -> bool {
        let adj1_lower = adj1.to_lowercase();
        let adj2_lower = adj2.to_lowercase();

        // Define opposing adjustment pairs
        let opposing_pairs = [
            ("increase", "reduce"),
            ("increase", "decrease"),
            ("stiffen", "soften"),
            ("open", "close"),
            ("forward", "rearward"),
            ("forward", "backward"),
        ];

        for (op1, op2) in &opposing_pairs {
            if (adj1_lower.contains(op1) && adj2_lower.contains(op2))
                || (adj1_lower.contains(op2) && adj2_lower.contains(op1))
            {
                return true;
            }
        }

        false
    }
}

impl Default for RecommendationEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_FINDINGS: [FindingType; 15] = [
        FindingType::CornerEntryUndersteer,
        FindingType::CornerEntryOversteer,
        FindingType::CornerEntryInstability,
        FindingType::MidCornerUndersteer,
        FindingType::MidCornerOversteer,
        FindingType::CornerExitUndersteer,
        FindingType::CornerExitPowerOversteer,
        FindingType::CornerExitSnapOversteer,
        FindingType::FrontBrakeLock,
        FindingType::RearBrakeLock,
        FindingType::BrakingInstability,
        FindingType::TireOverheating,
        FindingType::TireCold,
        FindingType::BottomingOut,
        FindingType::ExcessiveTrailbraking,
    ];

    const ALL_PROFILES: [SetupProfile; 3] =
        [SetupProfile::Generic, SetupProfile::Acc, SetupProfile::Lmu];

    fn recs(finding: FindingType, profile: SetupProfile) -> Vec<SetupRecommendation> {
        RecommendationEngine::new().get_recommendations(&finding, profile, None)
    }

    fn has(recs: &[SetupRecommendation], parameter: &str) -> bool {
        recs.iter().any(|r| r.parameter == parameter)
    }

    #[test]
    fn test_every_finding_has_recommendations_in_every_game() {
        for profile in ALL_PROFILES {
            for finding in ALL_FINDINGS {
                let recs = recs(finding.clone(), profile);
                assert!(
                    !recs.is_empty(),
                    "{:?} has no recommendations for {}",
                    finding,
                    profile
                );
                for rec in &recs {
                    assert!(!rec.parameter.is_empty());
                    assert!(!rec.adjustment.is_empty());
                    assert!(!rec.description.is_empty());
                    assert!((1..=5).contains(&rec.priority));
                }
            }
        }
    }

    #[test]
    fn test_no_duplicate_parameters_within_a_finding() {
        for profile in ALL_PROFILES {
            for finding in ALL_FINDINGS {
                let recs = recs(finding.clone(), profile);
                let mut names: Vec<_> = recs.iter().map(|r| &r.parameter).collect();
                names.sort();
                names.dedup();
                assert_eq!(
                    names.len(),
                    recs.len(),
                    "{:?}/{} repeats a parameter",
                    finding,
                    profile
                );
            }
        }
    }

    #[test]
    fn test_game_profile_from_source() {
        assert_eq!(SetupProfile::from(GameSource::ACC), SetupProfile::Acc);
        assert_eq!(SetupProfile::from(GameSource::LMU), SetupProfile::Lmu);
        assert_eq!(
            SetupProfile::from(GameSource::IRacing),
            SetupProfile::Generic
        );
    }

    #[test]
    fn test_acc_omits_settings_gt3_cars_lack() {
        let exit = recs(FindingType::CornerExitPowerOversteer, SetupProfile::Acc);
        assert!(has(&exit, "Differential Preload"));
        assert!(!exit.iter().any(|r| r.parameter.contains("Locking")));

        let entry = recs(FindingType::CornerEntryOversteer, SetupProfile::Acc);
        assert!(!entry.iter().any(|r| r.parameter.contains("Migration")));

        let bottoming = recs(FindingType::BottomingOut, SetupProfile::Acc);
        assert!(has(&bottoming, "Bumpstop Rate"));
        assert!(!bottoming.iter().any(|r| r.parameter.contains("Heave")));
    }

    #[test]
    fn test_acc_uses_garage_names() {
        let mid = recs(FindingType::MidCornerUndersteer, SetupProfile::Acc);
        assert!(has(&mid, "Splitter"));
        assert!(!has(&mid, "Front Wing"));

        let entry = recs(FindingType::CornerEntryUndersteer, SetupProfile::Acc);
        assert!(has(&entry, "Front Bump"));
        assert!(has(&entry, "Rear Rebound"));
    }

    #[test]
    fn test_lmu_uses_garage_names() {
        let entry = recs(FindingType::CornerEntryUndersteer, SetupProfile::Lmu);
        assert!(has(&entry, "Front Anti-Sway Bar"));
        assert!(has(&entry, "Front Slow Bump"));
        let toe = entry
            .iter()
            .find(|r| r.parameter == "Front Toe In")
            .unwrap();
        assert!(toe.adjustment.starts_with("Reduce"));

        let bottoming = recs(FindingType::BottomingOut, SetupProfile::Lmu);
        assert!(has(&bottoming, "Packers"));
        assert!(has(&bottoming, "Third Springs"));
    }

    #[test]
    fn test_lmu_replaces_front_aero_with_rake() {
        let mid = recs(FindingType::MidCornerUndersteer, SetupProfile::Lmu);
        assert!(!mid.iter().any(|r| r.parameter.contains("Splitter")));
        let rh = mid
            .iter()
            .find(|r| r.parameter == "Front Ride Height")
            .unwrap();
        assert_eq!(rh.adjustment, "Reduce");
    }

    #[test]
    fn test_lmu_offers_brake_migration_and_diff_power() {
        let rear_lock = recs(FindingType::RearBrakeLock, SetupProfile::Lmu);
        assert!(has(&rear_lock, "Brake Migration"));

        let exit = recs(FindingType::CornerExitPowerOversteer, SetupProfile::Lmu);
        assert!(has(&exit, "Differential Power"));
        assert!(has(&exit, "Traction Control (TC)"));
    }

    fn lmu_settings(tc_max: u8, migration_max: u8, arb_max: u8) -> CarSettings {
        let s = |value, max| {
            Some(AdjustableSetting {
                value,
                max: Some(max),
            })
        };
        CarSettings {
            tc: s(3, tc_max),
            brake_migration: s(1, migration_max),
            front_anti_roll_bar: s(2, arb_max),
            rear_anti_roll_bar: s(2, arb_max),
            front_brake_bias_pct: Some(0.542),
            ..Default::default()
        }
    }

    fn recs_with(finding: FindingType, settings: &CarSettings) -> Vec<SetupRecommendation> {
        RecommendationEngine::new().get_recommendations(&finding, SetupProfile::Lmu, Some(settings))
    }

    #[test]
    fn test_current_settings_are_shown() {
        let settings = lmu_settings(10, 5, 7);
        let exit = recs_with(FindingType::CornerExitPowerOversteer, &settings);
        let tc = exit
            .iter()
            .find(|r| r.parameter == "Traction Control (TC)")
            .unwrap();
        assert!(
            tc.description.ends_with("Currently 3/10"),
            "{}",
            tc.description
        );

        let lock = recs_with(FindingType::FrontBrakeLock, &settings);
        let bias = lock.iter().find(|r| r.parameter == "Brake Bias").unwrap();
        assert!(
            bias.description.ends_with("Currently 54.2% front"),
            "{}",
            bias.description
        );
    }

    #[test]
    fn test_missing_driver_aids_are_hidden() {
        let settings = lmu_settings(0, 0, 0);
        let exit = recs_with(FindingType::CornerExitPowerOversteer, &settings);
        assert!(
            !exit
                .iter()
                .any(|r| r.parameter.starts_with("Traction Control"))
        );

        let rear_lock = recs_with(FindingType::RearBrakeLock, &settings);
        assert!(!rear_lock.iter().any(|r| r.parameter == "Brake Migration"));

        // Anti-roll bars without an in-car adjuster can still be changed in the garage
        let mid = recs_with(FindingType::MidCornerOversteer, &settings);
        let arb = mid
            .iter()
            .find(|r| r.parameter == "Rear Anti-Sway Bar")
            .unwrap();
        assert!(!arb.description.contains("Currently"));
    }

    #[test]
    fn test_setup_category_equality_and_hash() {
        use std::collections::HashSet;
        assert_ne!(SetupCategory::Aerodynamics, SetupCategory::Suspension);
        let set: HashSet<_> = [SetupCategory::Aerodynamics, SetupCategory::Aerodynamics].into();
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn test_category_follows_parameter() {
        let recs = recs(FindingType::CornerEntryUndersteer, SetupProfile::Generic);
        let bias = recs.iter().find(|r| r.parameter == "Brake Bias").unwrap();
        assert_eq!(bias.category, SetupCategory::Brakes);
        let cats: std::collections::HashSet<_> = recs.iter().map(|r| r.category.clone()).collect();
        assert!(cats.len() > 1);
    }

    #[test]
    fn test_tire_overheating_recommendations() {
        for profile in ALL_PROFILES {
            let recs = recs(FindingType::TireOverheating, profile);
            assert!(recs.iter().any(
                |r| r.parameter == "Brake Ducts" && r.category == SetupCategory::TireManagement
            ));
        }
    }

    #[test]
    fn test_brake_lock_recommendations() {
        for profile in ALL_PROFILES {
            let front = recs(FindingType::FrontBrakeLock, profile);
            assert!(
                front
                    .iter()
                    .any(|r| r.parameter == "Brake Bias" && r.adjustment.contains("Rearward"))
            );
            let rear = recs(FindingType::RearBrakeLock, profile);
            assert!(
                rear.iter()
                    .any(|r| r.parameter == "Brake Bias" && r.adjustment.contains("Forward"))
            );
        }
    }
}

#[cfg(test)]
mod proptests {
    use super::*;
    use proptest::prelude::*;

    fn finding_type() -> impl Strategy<Value = FindingType> {
        prop_oneof![
            Just(FindingType::CornerEntryUndersteer),
            Just(FindingType::CornerEntryOversteer),
            Just(FindingType::CornerEntryInstability),
            Just(FindingType::MidCornerUndersteer),
            Just(FindingType::MidCornerOversteer),
            Just(FindingType::CornerExitUndersteer),
            Just(FindingType::CornerExitPowerOversteer),
            Just(FindingType::CornerExitSnapOversteer),
            Just(FindingType::FrontBrakeLock),
            Just(FindingType::RearBrakeLock),
            Just(FindingType::BrakingInstability),
            Just(FindingType::TireOverheating),
            Just(FindingType::TireCold),
            Just(FindingType::BottomingOut),
            Just(FindingType::ExcessiveTrailbraking),
        ]
    }

    fn profile() -> impl Strategy<Value = SetupProfile> {
        prop_oneof![
            Just(SetupProfile::Generic),
            Just(SetupProfile::Acc),
            Just(SetupProfile::Lmu),
        ]
    }

    // **Feature: setup-assistant, Property 7: Finding to recommendation mapping**
    // **Validates: Requirements 4.1**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_finding_to_recommendation_mapping(finding_type in finding_type(), profile in profile()) {
            let engine = RecommendationEngine::new();
            let recommendations = engine.get_recommendations(&finding_type, profile, None);
            prop_assert!(
                !recommendations.is_empty(),
                "Finding type {:?} should have at least one recommendation for {}",
                finding_type,
                profile
            );
        }
    }
}
