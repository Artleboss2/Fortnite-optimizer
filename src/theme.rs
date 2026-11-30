//! Theme « Obsidian rond » : surfaces anthracite, angles arrondis, accent vert.
//!
//! Aucune animation, aucun dégradé, aucun flou : uniquement des aplats, des
//! bordures d'1px et des rayons. Le rendu reste strictement événementiel.

use iced::widget::text::LineHeight;
use iced::widget::{button, container, text_input};
use iced::{
    font::{Family, Stretch, Style as FontStyle, Weight},
    Background, Border, Color, Font, Shadow, Theme,
};

/// Rayon des blocs (cartes, panneaux).
pub const R_CARD: f32 = 16.0;
/// Rayon des contrôles (boutons, champs).
pub const R_CTRL: f32 = 10.0;
/// Rayon des pastilles.
pub const R_PILL: f32 = 999.0;

/// Police principale embarquée : Poppins (voir `assets/fonts/poppins-*.ttf`).
pub const MONO: Font = Font {
    family: Family::Name("Poppins"),
    weight: Weight::Normal,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

/// Poppins Medium, pour les libellés d'interface.
pub const MONO_MEDIUM: Font = Font {
    family: Family::Name("Poppins"),
    weight: Weight::Medium,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

/// Poppins SemiBold, pour les titres.
pub const MONO_BOLD: Font = Font {
    family: Family::Name("Poppins"),
    weight: Weight::Semibold,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

/// FontAwesome 6 Free Solid (`assets/fonts/fa-solid-900.ttf`).
pub const ICON: Font = Font {
    family: Family::Name("Font Awesome 6 Free Solid"),
    weight: Weight::Black,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

/// Interligne constant : évite tout décalage vertical des textes.
pub const LINE: LineHeight = LineHeight::Relative(1.35);

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub inverted: bool,
}

impl Palette {
    pub const fn new(inverted: bool) -> Self {
        Self { inverted }
    }

    pub fn bg(&self) -> Color {
        if self.inverted {
            rgb(247, 247, 249)
        } else {
            rgb(10, 10, 12)
        }
    }

    /// Fond des panneaux.
    pub fn surface(&self) -> Color {
        if self.inverted {
            rgb(255, 255, 255)
        } else {
            rgb(20, 20, 23)
        }
    }

    /// Fond des contrôles (champs, boutons secondaires).
    pub fn surface_hi(&self) -> Color {
        if self.inverted {
            rgb(240, 240, 243)
        } else {
            rgb(28, 28, 32)
        }
    }

    pub fn fg(&self) -> Color {
        if self.inverted {
            rgb(17, 17, 20)
        } else {
            rgb(245, 245, 247)
        }
    }

    pub fn muted(&self) -> Color {
        if self.inverted {
            rgb(107, 107, 114)
        } else {
            rgb(139, 139, 148)
        }
    }

    pub fn border(&self) -> Color {
        if self.inverted {
            rgb(226, 226, 231)
        } else {
            rgb(39, 39, 45)
        }
    }

    pub fn border_active(&self) -> Color {
        self.muted()
    }

    /// Accent unique de l'interface (vert Freebuff).
    pub fn accent(&self) -> Color {
        if self.inverted {
            rgb(11, 138, 87)
        } else {
            rgb(62, 213, 152)
        }
    }

    pub fn accent_soft(&self) -> Color {
        if self.inverted {
            rgb(226, 245, 236)
        } else {
            rgb(24, 48, 40)
        }
    }

    /// Texte posé sur l'accent (toujours sombre).
    pub fn on_accent(&self) -> Color {
        rgb(8, 16, 12)
    }

    pub fn iced_theme(&self) -> Theme {
        if self.inverted {
            Theme::Light
        } else {
            Theme::Dark
        }
    }
}

fn radius(r: f32) -> iced::border::Radius {
    r.into()
}

fn outline(color: Color, width: f32, r: f32) -> Border {
    Border {
        color,
        width,
        radius: radius(r),
    }
}

fn bg(color: Color) -> Option<Background> {
    Some(Background::Color(color))
}

// ---------------------------------------------------------------------------
// Conteneurs
// ---------------------------------------------------------------------------

/// Fond de fenêtre, sans bordure.
pub fn window(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        background: bg(p.bg()),
        text_color: Some(p.fg()),
        ..container::Style::default()
    }
}

/// Bloc arrondi : surface + bordure discrète.
pub fn card(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        background: bg(p.surface()),
        text_color: Some(p.fg()),
        border: outline(p.border(), 1.0, R_CARD),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Sous-bloc arrondi sans fond.
pub fn frame(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        text_color: Some(p.fg()),
        border: outline(p.border(), 1.0, R_CTRL),
        snap: true,
        ..container::Style::default()
    }
}

/// Sous-bloc accentué (bordure claire).
pub fn frame_active(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        text_color: Some(p.fg()),
        border: outline(p.border_active(), 1.0, R_CTRL),
        snap: true,
        ..container::Style::default()
    }
}

/// Zone transparente.
pub fn bare(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        text_color: Some(p.fg()),
        ..container::Style::default()
    }
}

/// Pastille pleine (tags, états).
pub fn chip(p: Palette, active: bool) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        background: bg(if active { p.accent_soft() } else { p.surface_hi() }),
        text_color: Some(if active { p.accent() } else { p.muted() }),
        border: outline(if active { p.accent() } else { p.border() }, 1.0, R_PILL),
        ..container::Style::default()
    }
}

// ---------------------------------------------------------------------------
// Boutons
// ---------------------------------------------------------------------------

fn button_style(background: Option<Color>, text: Color, border: Color, r: f32) -> button::Style {
    button::Style {
        background: background.map(Background::Color),
        text_color: text,
        border: outline(border, 1.0, r),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Bouton principal : accent plein, texte sombre.
pub fn solid(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let fill = if hovered {
            mix(p.accent(), p.fg(), 0.18)
        } else {
            p.accent()
        };
        button_style(Some(fill), p.on_accent(), fill, R_CTRL)
    }
}

/// Bouton secondaire : surface haute, bordure discrète.
pub fn ghost(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| match status {
        button::Status::Hovered | button::Status::Pressed => {
            button_style(Some(p.surface_hi()), p.fg(), p.border_active(), R_CTRL)
        }
        _ => button_style(Some(p.surface_hi()), p.fg(), p.border(), R_CTRL),
    }
}

/// Bouton de navigation : sélection arrondie, sans bordure au repos.
pub fn nav(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| {
        let hovered = matches!(
            status,
            button::Status::Hovered | button::Status::Pressed
        );
        if active {
            button_style(Some(p.surface_hi()), p.fg(), p.border(), 12.0)
        } else if hovered {
            button_style(Some(p.surface()), p.fg(), p.surface(), 12.0)
        } else {
            button_style(None, p.muted(), p.bg(), 12.0)
        }
    }
}

/// Bouton d'icône (barre de titre, contrôles compacts).
pub fn icon_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if hovered {
            button_style(Some(p.surface_hi()), p.fg(), p.surface_hi(), 8.0)
        } else {
            button_style(None, p.muted(), p.bg(), 8.0)
        }
    }
}

// ---------------------------------------------------------------------------
// Champs de saisie
// ---------------------------------------------------------------------------

pub fn input(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style + Copy {
    move |_, status| {
        let focused = matches!(status, text_input::Status::Focused { .. });
        text_input::Style {
            background: Background::Color(p.surface_hi()),
            border: outline(
                if focused { p.accent() } else { p.border() },
                1.0,
                R_CTRL,
            ),
            icon: p.muted(),
            placeholder: p.muted(),
            value: p.fg(),
            selection: Color { a: 0.28, ..p.accent() },
        }
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

/// Barre ASCII conservée pour les vues qui l'utilisent encore.
pub fn ascii_bar(ratio: f32, width: usize) -> String {
    let ratio = ratio.clamp(0.0, 1.0);
    let filled = (ratio * width as f32).round() as usize;
    let mut out = String::with_capacity(width * 3);
    for i in 0..width {
        out.push(if i < filled { '█' } else { '░' });
    }
    out
}
