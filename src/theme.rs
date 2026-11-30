//! Thème « Warm Obsidian Glass ».
//!
//! Surfaces de gris chauds superposées, accents corail, arrondis généreux.
//! Aucune animation, aucun flou calculé au rendu : uniquement des aplats, des
//! bordures translucides et des ombres statiques. Le rendu reste strictement
//! événementiel (0 % CPU au repos).

use iced::widget::text::LineHeight;
use iced::widget::{button, container, text_input};
use iced::{
    font::{Family, Stretch, Style as FontStyle, Weight},
    Background, Border, Color, Font, Shadow, Theme, Vector,
};

/// Rayon des grandes cartes.
pub const R_CARD: f32 = 22.0;
/// Rayon des contrôles (boutons, champs compacts).
pub const R_CTRL: f32 = 12.0;
/// Rayon des pastilles et pilules.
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

fn alpha(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        a,
        ..rgb(r, g, b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub inverted: bool,
}

impl Palette {
    pub const fn new(inverted: bool) -> Self {
        Self { inverted }
    }

    /// Fond général de la fenêtre (jamais du noir pur).
    pub fn bg(&self) -> Color {
        if self.inverted {
            rgb(245, 242, 239)
        } else {
            rgb(22, 21, 20)
        }
    }

    /// Surface principale (panneaux, cartes).
    pub fn surface(&self) -> Color {
        if self.inverted {
            rgb(255, 255, 255)
        } else {
            rgb(36, 34, 32)
        }
    }

    /// Surface haute (contrôles, éléments de liste).
    pub fn surface_hi(&self) -> Color {
        if self.inverted {
            rgb(240, 236, 232)
        } else {
            rgb(46, 43, 41)
        }
    }

    /// Fond creusé (champs de saisie, zone de notes).
    pub fn inset(&self) -> Color {
        if self.inverted {
            rgb(250, 248, 246)
        } else {
            rgb(27, 25, 24)
        }
    }

    pub fn fg(&self) -> Color {
        if self.inverted {
            rgb(28, 25, 23)
        } else {
            rgb(247, 246, 245)
        }
    }

    /// Texte secondaire.
    pub fn muted(&self) -> Color {
        if self.inverted {
            rgb(120, 113, 108)
        } else {
            rgb(168, 162, 158)
        }
    }

    /// Texte tertiaire (libellés de champs, méta).
    pub fn dim(&self) -> Color {
        if self.inverted {
            rgb(146, 139, 133)
        } else {
            rgb(120, 113, 108)
        }
    }

    pub fn border(&self) -> Color {
        if self.inverted {
            alpha(28, 25, 23, 0.10)
        } else {
            alpha(255, 255, 255, 0.07)
        }
    }

    /// Bordure claire (arête supérieure, éléments actifs).
    pub fn border_strong(&self) -> Color {
        if self.inverted {
            alpha(28, 25, 23, 0.18)
        } else {
            alpha(255, 255, 255, 0.14)
        }
    }

    /// Accent de marque : corail.
    pub fn accent(&self) -> Color {
        if self.inverted {
            rgb(214, 63, 19)
        } else {
            rgb(255, 90, 44)
        }
    }

    pub fn accent_hover(&self) -> Color {
        if self.inverted {
            rgb(232, 76, 28)
        } else {
            rgb(255, 112, 72)
        }
    }

    /// Fond d'accent translucide (pastilles, onglet actif).
    pub fn accent_soft(&self) -> Color {
        if self.inverted {
            alpha(255, 90, 44, 0.14)
        } else {
            alpha(255, 90, 44, 0.16)
        }
    }

    /// Texte posé sur l'accent.
    pub fn on_accent(&self) -> Color {
        rgb(255, 255, 255)
    }

    pub fn positive(&self) -> Color {
        if self.inverted {
            rgb(22, 140, 71)
        } else {
            rgb(74, 222, 128)
        }
    }

    pub fn warning(&self) -> Color {
        if self.inverted {
            rgb(180, 116, 10)
        } else {
            rgb(251, 191, 36)
        }
    }

    pub fn danger(&self) -> Color {
        if self.inverted {
            rgb(198, 40, 40)
        } else {
            rgb(248, 113, 113)
        }
    }

    /// Fond translucide clair, pour les boutons secondaires.
    pub fn glass(&self) -> Color {
        if self.inverted {
            alpha(28, 25, 23, 0.05)
        } else {
            alpha(255, 255, 255, 0.06)
        }
    }

    pub fn glass_hover(&self) -> Color {
        if self.inverted {
            alpha(28, 25, 23, 0.10)
        } else {
            alpha(255, 255, 255, 0.12)
        }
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

fn shadow(p: Palette, blur: f32, dy: f32, opacity: f32) -> Shadow {
    Shadow {
        color: alpha(0, 0, 0, if p.inverted { opacity * 0.4 } else { opacity }),
        offset: Vector::new(0.0, dy),
        blur_radius: blur,
    }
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

/// Bloc arrondi : surface + bordure translucide + ombre statique.
pub fn card(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        background: bg(p.surface()),
        text_color: Some(p.fg()),
        border: outline(p.border(), 1.0, R_CARD),
        shadow: shadow(p, 28.0, 10.0, 0.34),
        snap: true,
    }
}

/// Carte surélevée (KPI, encarts).
pub fn elevated(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        background: bg(p.surface_hi()),
        text_color: Some(p.fg()),
        border: outline(p.border(), 1.0, R_CTRL),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Sous-bloc translucide (ligne de liste, encart discret).
pub fn frame(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        text_color: Some(p.fg()),
        background: bg(p.glass()),
        border: outline(p.border(), 1.0, R_CTRL),
        snap: true,
        ..container::Style::default()
    }
}

/// Sous-bloc accentué (bordure corail).
pub fn frame_active(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        text_color: Some(p.fg()),
        background: bg(p.accent_soft()),
        border: outline(p.accent(), 1.0, R_CTRL),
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
        background: bg(if active { p.accent_soft() } else { p.glass() }),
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

/// Bouton principal : corail plein, texte blanc, forme pilule.
pub fn solid(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let fill = if hovered {
            p.accent_hover()
        } else {
            p.accent()
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: p.on_accent(),
            border: outline(fill, 0.0, R_PILL),
            shadow: shadow(p, 18.0, 6.0, 0.30),
            snap: true,
        }
    }
}

/// Bouton secondaire en verre : fond translucide, bordure fine.
pub fn ghost(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| match status {
        button::Status::Hovered | button::Status::Pressed => {
            button_style(Some(p.glass_hover()), p.fg(), p.border_strong(), R_PILL)
        }
        _ => button_style(Some(p.glass()), p.muted(), p.border(), R_PILL),
    }
}

/// Bouton de navigation : pilule, sélection corail.
pub fn nav(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| {
        let hovered = matches!(
            status,
            button::Status::Hovered | button::Status::Pressed
        );
        if active {
            button_style(Some(p.accent_soft()), p.accent(), p.accent_soft(), R_PILL)
        } else if hovered {
            button_style(Some(p.glass_hover()), p.fg(), p.glass_hover(), R_PILL)
        } else {
            button_style(None, p.muted(), Color::TRANSPARENT, R_PILL)
        }
    }
}

/// Bouton d'icône (contrôles de fenêtre, actions compactes).
pub fn icon_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if hovered {
            button_style(Some(p.glass_hover()), p.fg(), p.glass_hover(), 10.0)
        } else {
            button_style(None, p.muted(), Color::TRANSPARENT, 10.0)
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
            background: Background::Color(p.inset()),
            border: outline(
                if focused { p.accent() } else { p.border() },
                1.0,
                R_PILL,
            ),
            icon: p.muted(),
            placeholder: p.dim(),
            value: p.fg(),
            selection: alpha(255, 90, 44, 0.32),
        }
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
