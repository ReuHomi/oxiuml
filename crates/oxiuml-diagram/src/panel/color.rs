/// Explicit panel color, before applying foreground or background alpha.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Color {
    /// A named color that can resolve differently by theme.
    Named(UmletColor),
    /// An RGB value independent of the theme.
    Rgb {
        /// Red channel.
        r: u8,
        /// Green channel.
        g: u8,
        /// Blue channel.
        b: u8,
    },
    /// `UMLet` `transparent` or `none`; RGB comes from the theme background.
    /// Explicit foreground/background rules still determine effective alpha.
    Transparent,
}

/// The opaque colors in `UMLet`'s named color table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UmletColor {
    /// `red`.
    Red,
    /// `green`.
    Green,
    /// `blue`.
    Blue,
    /// `yellow`.
    Yellow,
    /// `magenta`.
    Magenta,
    /// `white`.
    White,
    /// `black`.
    Black,
    /// `orange`.
    Orange,
    /// `cyan`.
    Cyan,
    /// `dark_gray`.
    DarkGray,
    /// `gray`.
    Gray,
    /// `light_gray`.
    LightGray,
    /// `pink`.
    Pink,
}

impl UmletColor {
    /// Canonical lowercase `UMLet` spelling.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Yellow => "yellow",
            Self::Magenta => "magenta",
            Self::White => "white",
            Self::Black => "black",
            Self::Orange => "orange",
            Self::Cyan => "cyan",
            Self::DarkGray => "dark_gray",
            Self::Gray => "gray",
            Self::LightGray => "light_gray",
            Self::Pink => "pink",
        }
    }

    /// The RGB triple from the light theme table.
    #[must_use]
    pub const fn light_rgb(self) -> [u8; 3] {
        match self {
            Self::Red => [255, 0, 0],
            Self::Green => [0, 255, 0],
            Self::Blue => [0, 0, 255],
            Self::Yellow => [255, 255, 0],
            Self::Magenta => [255, 0, 255],
            Self::White => [255, 255, 255],
            Self::Black => [0, 0, 0],
            Self::Orange => [255, 165, 0],
            Self::Cyan => [0, 255, 255],
            Self::DarkGray => [70, 70, 70],
            Self::Gray => [120, 120, 120],
            Self::LightGray => [200, 200, 200],
            Self::Pink => [255, 175, 175],
        }
    }

    /// The RGB triple from the dark theme table.
    #[must_use]
    pub const fn dark_rgb(self) -> [u8; 3] {
        match self {
            Self::Red => [255, 100, 100],
            Self::Green => [100, 255, 100],
            Self::Blue => [100, 100, 255],
            Self::Yellow => [255, 255, 100],
            _ => self.light_rgb(),
        }
    }

    pub(super) fn from_name(name: &str) -> Option<Self> {
        [
            Self::Red,
            Self::Green,
            Self::Blue,
            Self::Yellow,
            Self::Magenta,
            Self::White,
            Self::Black,
            Self::Orange,
            Self::Cyan,
            Self::DarkGray,
            Self::Gray,
            Self::LightGray,
            Self::Pink,
        ]
        .into_iter()
        .find(|color| name.eq_ignore_ascii_case(color.name()))
    }
}

impl Color {
    pub(crate) fn from_umlet(raw: &str) -> Option<Self> {
        if raw.eq_ignore_ascii_case("transparent") || raw.eq_ignore_ascii_case("none") {
            return Some(Self::Transparent);
        }
        let named = match raw {
            "darkgray" => "dark_gray",
            "lightgray" => "light_gray",
            _ => raw,
        };
        if let Some(color) = UmletColor::from_name(named) {
            return Some(Self::Named(color));
        }
        // Java Integer.decode permits a sign before the radix prefix and uses octal
        // for a leading 0. Keep its signed range and take the low 24 RGB bits.
        let (negative, digits) = raw.strip_prefix('-').map_or_else(
            || (false, raw.strip_prefix('+').unwrap_or(raw)),
            |digits| (true, digits),
        );
        let (radix, digits) = if let Some(hex) = digits
            .strip_prefix('#')
            .or_else(|| digits.strip_prefix("0x"))
            .or_else(|| digits.strip_prefix("0X"))
        {
            (16, hex)
        } else if digits.len() > 1 && digits.starts_with('0') {
            (8, &digits[1..])
        } else {
            (10, digits)
        };
        if digits.starts_with(['-', '+']) {
            return None;
        }
        let magnitude = i64::from_str_radix(digits, radix).ok()?;
        let integer = i32::try_from(if negative { -magnitude } else { magnitude }).ok()?;
        let [_, r, g, b] = integer.to_be_bytes();
        Some(Self::Rgb { r, g, b })
    }
}
