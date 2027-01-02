//! Every monitor setting ScreenLUT knows: its number, what its values mean and how it is shown.
//! Factory resets, inputs, power and button locks are missing on purpose.

use serde::{Deserialize, Serialize};

/// The order is the order of restoring. HDR goes back first, because many monitors lock settings
/// in HDR. Then everything that changes other settings with it: low blue light, for example, also
/// moves the colour temperature and the brightness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Feature {
    /// 0 or 1
    Hdr,
    /// How bright SDR programs are in HDR, in nits
    White,
    Mode,
    StandardMode,
    BlueLight,
    Preset,
    Temperature,
    Gamma,
    Brightness,
    Contrast,
    Backlight,
    BlackBoost,
    Sharpness,
    Red,
    Green,
    Blue,
    Saturation,
    Hue,
    BlackRed,
    BlackGreen,
    BlackBlue,
    SaturationRed,
    SaturationYellow,
    SaturationGreen,
    SaturationCyan,
    SaturationBlue,
    SaturationMagenta,
    HueRed,
    HueYellow,
    HueGreen,
    HueCyan,
    HueBlue,
    HueMagenta,
    Overdrive,
    RefreshNumber,
    Volume,
}

/// Where a setting is inside the monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A number of the DDC/CI standard, or one of the maker
    Code(u8),
    /// Several settings share one number. `select` says which of them `data` means right now.
    Bank { select: u8, index: u8, data: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Values {
    /// From 0 to the maximum that the monitor gives
    Scale,
    Choice(&'static [(i32, &'static str)]),
    Switch,
    Gamma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Picture,
    Colour,
    BlackLevel,
    SixSaturation,
    SixHue,
    Screen,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::Picture,
        Group::Colour,
        Group::BlackLevel,
        Group::SixSaturation,
        Group::SixHue,
        Group::Screen,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::Picture => "Picture",
            Group::Colour => "Colour",
            Group::BlackLevel => "Black level",
            Group::SixSaturation => "Strength of each colour",
            Group::SixHue => "Shade of each colour",
            Group::Screen => "Screen",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Group::Picture => "Light and contrast of the screen",
            Group::Colour => "Colour of white, and of everything else with it",
            Group::BlackLevel => "How much red, green and blue light is left in black",
            Group::SixSaturation => "How strong one colour is on this screen",
            Group::SixHue => "Which shade one colour has on this screen",
            Group::Screen => "Things that are not about colour",
        }
    }

    /// Long lists of fine settings stay closed until somebody wants them.
    pub fn is_fine(self) -> bool {
        matches!(
            self,
            Group::BlackLevel | Group::SixSaturation | Group::SixHue
        )
    }
}

pub struct Fact {
    pub feature: Feature,
    pub place: Place,
    pub values: Values,
    pub group: Group,
    pub title: &'static str,
    pub about: &'static str,
    /// Only monitors of this maker have it
    pub maker: Option<&'static str>,
}

const PRESETS: &[(i32, &str)] = &[
    (1, "sRGB"),
    (2, "Native"),
    (3, "4000 K, very warm"),
    (4, "5000 K, warm"),
    (5, "6500 K"),
    (6, "7500 K"),
    (7, "8200 K"),
    (8, "9300 K, cool"),
    (9, "10000 K"),
    (10, "11500 K, very cool"),
    (11, "User 1"),
    (12, "User 2"),
    (13, "User 3"),
];

const MODES: &[(i32, &str)] = &[
    (0, "Standard"),
    (1, "Office"),
    (2, "Mixed"),
    (3, "Film"),
    (4, "User"),
    (5, "Games"),
    (6, "Sports"),
    (7, "Professional"),
    (8, "Standard, medium power"),
    (9, "Standard, low power"),
    (10, "Demo"),
    (0xF0, "Dynamic contrast"),
];

const ACER_MODES: &[(i32, &str)] = &[
    (0, "User"),
    (1, "Standard"),
    (2, "ECO"),
    (3, "Graphic"),
    (5, "Action"),
    (6, "Racing"),
    (7, "Sports"),
    (11, "HDR"),
];

const ACER_TEMPERATURES: &[(i32, &str)] = &[
    (0, "Warm"),
    (1, "Normal"),
    (2, "Cool"),
    (3, "Blue light"),
    (4, "User"),
];

const ACER_BLUE: &[(i32, &str)] = &[
    (0, "Standard"),
    (1, "Level 1"),
    (2, "Level 2"),
    (3, "Level 3"),
    (4, "Level 4"),
];

const ACER_OVERDRIVE: &[(i32, &str)] = &[(0, "Off"), (1, "Normal"), (2, "Extreme")];

const fn standard(
    feature: Feature,
    code: u8,
    group: Group,
    title: &'static str,
    about: &'static str,
) -> Fact {
    Fact {
        feature,
        place: Place::Code(code),
        values: Values::Scale,
        group,
        title,
        about,
        maker: None,
    }
}

const fn acer(
    feature: Feature,
    place: Place,
    values: Values,
    group: Group,
    title: &'static str,
    about: &'static str,
) -> Fact {
    Fact {
        feature,
        place,
        values,
        group,
        title,
        about,
        maker: Some("ACR"),
    }
}

const fn bank(select: u8, index: u8) -> Place {
    Place::Bank {
        select,
        index,
        data: select + 1,
    }
}

/// In the order of the window. The settings people use most are also read first.
pub const FACTS: &[Fact] = {
    use Feature::*;
    use Group::*;
    &[
        acer(
            Mode,
            Place::Code(0xE2),
            Values::Choice(ACER_MODES),
            Picture,
            "Picture mode",
            "Each mode remembers its own settings.",
        ),
        Fact {
            values: Values::Choice(MODES),
            ..standard(
                StandardMode,
                0xDC,
                Picture,
                "Picture mode",
                "A ready setup of the maker. It can change the settings below.",
            )
        },
        standard(
            Brightness,
            0x10,
            Picture,
            "Brightness",
            "How much light the screen gives. Less is easier on the eyes at night.",
        ),
        standard(
            Contrast,
            0x12,
            Picture,
            "Contrast",
            "Distance between dark and bright. Too much hides details in white.",
        ),
        standard(
            Backlight,
            0x6B,
            Picture,
            "Backlight",
            "The lamp behind the picture.",
        ),
        Fact {
            values: Values::Gamma,
            ..standard(
                Gamma,
                0x72,
                Picture,
                "Gamma",
                "A higher number makes the middle tones darker.",
            )
        },
        acer(
            BlackBoost,
            Place::Code(0xE5),
            Values::Scale,
            Picture,
            "Black boost",
            "Makes dark scenes easier to see.",
        ),
        standard(
            Sharpness,
            0x87,
            Picture,
            "Sharpness",
            "Harder edges. Too much makes bright lines around them.",
        ),
        Fact {
            values: Values::Choice(PRESETS),
            ..standard(
                Preset,
                0x14,
                Colour,
                "Colour preset",
                "Fewer kelvin are warmer, more are bluer.",
            )
        },
        acer(
            Temperature,
            bank(0xE7, 2),
            Values::Choice(ACER_TEMPERATURES),
            Colour,
            "Colour temperature",
            "Warm is yellowish, cool is bluish. Red, green and blue only work with User.",
        ),
        acer(
            BlueLight,
            bank(0xE7, 0),
            Values::Choice(ACER_BLUE),
            Colour,
            "Low blue light",
            "Less blue for the evening. It also changes brightness and temperature.",
        ),
        standard(Red, 0x16, Colour, "Red", "Red light of the whole screen"),
        standard(
            Green,
            0x18,
            Colour,
            "Green",
            "Green light of the whole screen",
        ),
        standard(Blue, 0x1A, Colour, "Blue", "Blue light of the whole screen"),
        standard(
            Saturation,
            0x8A,
            Colour,
            "Saturation",
            "How strong all colours are.",
        ),
        standard(
            Hue,
            0x90,
            Colour,
            "Hue",
            "Moves all colours to other shades.",
        ),
        acer(
            Overdrive,
            bank(0xE0, 4),
            Values::Choice(ACER_OVERDRIVE),
            Screen,
            "Over drive",
            "Faster pixels. Too much of it leaves bright edges behind moving things.",
        ),
        acer(
            RefreshNumber,
            bank(0xE0, 5),
            Values::Switch,
            Screen,
            "Show the refresh rate",
            "The monitor writes the number in a corner.",
        ),
        standard(
            Volume,
            0x62,
            Screen,
            "Volume of the monitor",
            "For its own speakers. Not saved in profiles.",
        ),
        standard(BlackRed, 0x6C, BlackLevel, "Red", ""),
        standard(BlackGreen, 0x6E, BlackLevel, "Green", ""),
        standard(BlackBlue, 0x70, BlackLevel, "Blue", ""),
        standard(SaturationRed, 0x59, SixSaturation, "Red", ""),
        standard(SaturationYellow, 0x5A, SixSaturation, "Yellow", ""),
        standard(SaturationGreen, 0x5B, SixSaturation, "Green", ""),
        standard(SaturationCyan, 0x5C, SixSaturation, "Cyan", ""),
        standard(SaturationBlue, 0x5D, SixSaturation, "Blue", ""),
        standard(SaturationMagenta, 0x5E, SixSaturation, "Magenta", ""),
        standard(HueRed, 0x9B, SixHue, "Red", ""),
        standard(HueYellow, 0x9C, SixHue, "Yellow", ""),
        standard(HueGreen, 0x9D, SixHue, "Green", ""),
        standard(HueCyan, 0x9E, SixHue, "Cyan", ""),
        standard(HueBlue, 0x9F, SixHue, "Blue", ""),
        standard(HueMagenta, 0xA0, SixHue, "Magenta", ""),
    ]
};

impl Feature {
    /// `None` for HDR and SDR brightness, which belong to Windows and not to the monitor.
    pub fn fact(self) -> Option<&'static Fact> {
        FACTS.iter().find(|f| f.feature == self)
    }

    pub fn in_monitor(self) -> bool {
        self.fact().is_some()
    }

    /// The monitor changes other settings together with this one.
    pub fn changes_others(self) -> bool {
        use Feature::*;
        matches!(
            self,
            Mode | StandardMode | Preset | Temperature | BlueLight | Red | Green | Blue
        )
    }

    /// Nothing else moves these, so a reset leaves them alone unless the user changed them here.
    pub fn stands_alone(self) -> bool {
        use Feature::*;
        matches!(self, Hdr | White | Volume | Overdrive | RefreshNumber)
    }
}

/// The standard wants gamma x 100 - 100 in the high byte. Some makers put it into the low one.
pub fn gamma_of(raw: i32) -> Option<i32> {
    [raw >> 8 & 0xFF, raw & 0xFF]
        .into_iter()
        .find(|v| (50..=200).contains(v))
        .map(|v| v + 100)
}

/// The same gamma as the monitor wants to hear it, in the style of its last answer.
pub fn with_gamma(raw: i32, gamma: i32) -> i32 {
    let value = gamma - 100;
    if (50..=200).contains(&(raw >> 8 & 0xFF)) {
        value << 8 | raw & 0xFF
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangerous_codes_can_never_be_sent() {
        // Resets, inputs, saving and power
        let never = [0x04, 0x05, 0x06, 0x08, 0x0A, 0x60, 0xB0, 0xD6];
        for fact in FACTS {
            match fact.place {
                Place::Code(code) => assert!(!never.contains(&code)),
                // 0 and 1 lock the buttons of the monitor
                Place::Bank { select, index, .. } => assert!(select != 0xE0 || index > 1),
            }
            assert_eq!(fact.feature.fact().unwrap().title, fact.title);
        }
    }

    #[test]
    fn both_ways_to_write_gamma_work() {
        assert_eq!(gamma_of(140), Some(240));
        assert_eq!(gamma_of(120 << 8 | 5), Some(220));
        assert_eq!(gamma_of(3), None);
        assert_eq!(with_gamma(140, 220), 120);
        assert_eq!(with_gamma(120 << 8 | 5, 240), 140 << 8 | 5);
    }
}
