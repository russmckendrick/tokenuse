//! Desktop colours for reports. Values mirror desktop/src/styles/tokens.css,
//! and a test compares the two so an app change cannot leave exports behind.
use super::*;

pub(super) type Rgb = [i32; 3];

pub(super) fn hex(color: &str) -> Rgb {
    let part = |i| i32::from_str_radix(&color[i..i + 2], 16).unwrap_or_default();
    [part(1), part(3), part(5)]
}
pub(super) fn css(color: Rgb) -> String {
    let [r, g, b] = color.map(|v| v.clamp(0, 255));
    format!("#{r:02x}{g:02x}{b:02x}")
}
pub(super) fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    [0, 1, 2].map(|i| (a[i] as f64 + (b[i] - a[i]) as f64 * t).round() as i32)
}

pub(super) struct Theme {
    pub id: &'static str,
    pub light: bool,
    pub surface: &'static str,
    pub canvas: &'static str,
    pub neutral: &'static str,
    pub ink: &'static str,
    pub muted: &'static str,
    pub faint: &'static str,
    pub line: &'static str,
    pub empty: &'static str,
    /// The chart series order, starting with the primary accent.
    pub series: [&'static str; 7],
    pub pulse: [&'static str; 9],
    pub flow: [&'static str; 9],
    /// The hot end of the hour heatmap: pink, coral, warm.
    pub trace: [&'static str; 3],
    /// Anthropic, OpenAI, Google, GitHub, Cursor, xAI, Meta, other.
    pub providers: [&'static str; 8],
}

pub(super) const NIGHT: Theme = Theme {
    id: "night",
    light: false,
    surface: "#0c0c10",
    canvas: "#101013",
    neutral: "#101013",
    ink: "#faf8f4",
    muted: "#b3b1bc",
    faint: "#93919d",
    line: "#29292f",
    empty: "#29292f",
    series: [
        "#ff9259", "#68d4d2", "#9e9cff", "#72deb1", "#dc91ea", "#ffc075", "#ff767f",
    ],
    pulse: [
        "#ffe1a5", "#ff9a4e", "#ff612d", "#db3e43", "#a73a77", "#6a44a0", "#372e66", "#1e1d36",
        "#0c0c10",
    ],
    flow: [
        "#d9ffef", "#72fbd8", "#1fd5df", "#1299e0", "#4054ce", "#493690", "#302858", "#1c1d39",
        "#0c0c10",
    ],
    trace: ["#e85ac4", "#ff5064", "#ff8044"],
    providers: [
        "#d97757", "#9fb8ad", "#8ab4f8", "#8b949e", "#7a7fee", "#c8cdd8", "#58a6ff", "#a1a7c3",
    ],
};

pub(super) const DAY: Theme = Theme {
    id: "day",
    light: true,
    surface: "#ffffff",
    canvas: "#eff2f9",
    neutral: "#f7f9fd",
    ink: "#111b35",
    muted: "#455471",
    faint: "#606e8a",
    line: "#dce2ef",
    empty: "#dfe5f1",
    series: [
        "#4745d9", "#006ca4", "#7950ce", "#00765c", "#ba2e93", "#995000", "#c22458",
    ],
    pulse: [
        "#fc509d", "#f13697", "#bb36e3", "#8241fa", "#4e52e5", "#5579f5", "#889eff", "#bdccff",
        "#ffffff",
    ],
    flow: [
        "#00b79e", "#00b7be", "#06a8e5", "#0080e6", "#175dd5", "#3866e7", "#719dfa", "#a9dfff",
        "#ffffff",
    ],
    trace: ["#00989f", "#9933d9", "#5545ec"],
    providers: [
        "#d97757", "#167969", "#2166c9", "#566781", "#5244c6", "#424c63", "#185eaa", "#646d87",
    ],
};

const PRIMARY: usize = 0;
const CYAN: usize = 1;
const SECONDARY: usize = 2;
const TERTIARY: usize = 3;
const MAGENTA: usize = 4;
const WARNING: usize = 5;

/// A colour by meaning, resolved per theme. The class lets HTML switch it with
/// the reader's scheme while print and images use the literal value.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Series(usize),
    Provider(usize),
}

impl Tone {
    /// Match desktop/src/charts/colors.ts regardless of the sort order.
    pub fn tool(label: &str) -> Self {
        Self::Series(match label {
            l if l == tool_short_label("codex") => PRIMARY,
            l if l == tool_short_label("claude-code") => MAGENTA,
            l if l == tool_short_label("copilot") => TERTIARY,
            l if l == tool_short_label("gemini") => CYAN,
            l if l == tool_short_label("muse-code") => WARNING,
            _ => SECONDARY,
        })
    }
    pub fn provider(label: &str) -> Self {
        use crate::models::Provider::*;
        let order = [Anthropic, OpenAI, Google, GitHub, Cursor, XAI, Meta];
        Self::Provider(
            order
                .iter()
                .position(|p| p.label() == label)
                .unwrap_or(order.len()),
        )
    }
    pub fn series(index: usize) -> Self {
        Self::Series(index % NIGHT.series.len())
    }
    pub fn color(self, theme: &Theme) -> &'static str {
        match self {
            Self::Series(i) => theme.series[i],
            Self::Provider(i) => theme.providers[i],
        }
    }
    pub fn class(self) -> String {
        match self {
            Self::Series(i) => format!("s{i}"),
            Self::Provider(i) => format!("p{i}"),
        }
    }
}

/// Input, output, cache read and cache write.
pub(super) const TOKEN_TONES: [Tone; 4] = [
    Tone::Series(SECONDARY),
    Tone::Series(PRIMARY),
    Tone::Series(CYAN),
    Tone::Series(MAGENTA),
];

impl Theme {
    pub fn accent(&self) -> &'static str {
        self.series[PRIMARY]
    }

    /// The desktop hour heatmap ramp, from an empty cell to the peak.
    pub fn heat(&self) -> [String; 7] {
        let tint = |t| css(mix(hex(self.neutral), hex(self.series[SECONDARY]), t));
        let [pink, coral, warm] = self.trace;
        [
            self.empty.into(),
            tint(0.26),
            tint(0.6),
            self.series[SECONDARY].into(),
            pink.into(),
            coral.into(),
            warm.into(),
        ]
    }

    /// Custom properties for the deck. All its colours come from here.
    pub fn variables(&self) -> String {
        let mut out = String::new();
        for (name, value) in [
            ("ink", self.ink),
            ("muted", self.muted),
            ("faint", self.faint),
            ("paper", self.surface),
            ("canvas", self.canvas),
            ("line", self.line),
            ("empty", self.empty),
        ] {
            let _ = write!(out, "--{name}:{value};");
        }
        for (i, color) in self.series.iter().enumerate() {
            let _ = write!(out, "--s{i}:{color};");
        }
        for (i, color) in self.providers.iter().enumerate() {
            let _ = write!(out, "--p{i}:{color};");
        }
        for (i, color) in self.heat().iter().enumerate() {
            let _ = write!(out, "--h{i}:{color};");
        }
        out
    }
}
