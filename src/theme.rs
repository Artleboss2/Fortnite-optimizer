//! Palette Obsidian : noir absolu, blanc pur, gris de structure.
//!
//! Aucune animation, aucun dégradé, aucun flou : uniquement des aplats et des
//! bordures de 1px. Le mode inversé échange `bg` et `fg` sans transition.

use iced::widget::{button, container, text_input};
use iced::{
    font::{Family, Stretch, Style as FontStyle, Weight},
    Background, Border, Color, Font, Shadow, Theme,
};

/// Police principale embarquée (`assets/fonts/allo.ttf`).
pub const MONO: Font = Font {
    family: Family::Name("IBM Plex Mono"),
    weight: Weight::Normal,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

/// Même police, graisse renforcée pour les titres.
pub const MONO_BOLD: Font = Font {
    family: Family::Name("IBM Plex Mono"),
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

const BLACK: Color = Color::from_rgb(0.0, 0.0, 0.0);
const WHITE: Color = Color::from_rgb(1.0, 1.0, 1.0);
const GREY: Color = Color::from_rgb(0.501_960_8, 0.501_960_8, 0.501_960_8); // #808080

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
            WHITE
        } else {
            BLACK
        }
    }

    pub fn surface(&self) -> Color {
        if self.inverted {
            Color::from_rgb(0.949, 0.949, 0.949) // #F2F2F2
        } else {
            Color::from_rgb(0.031, 0.031, 0.031) // #080808
        }
    }

    pub fn fg(&self) -> Color {
        if self.inverted {
            BLACK
        } else {
            WHITE
        }
    }

    pub fn muted(&self) -> Color {
        GREY
    }

    pub fn border(&self) -> Color {
        if self.inverted {
            Color::from_rgb(0.851, 0.851, 0.851) // #D9D9D9
        } else {
            Color::from_rgb(0.149, 0.149, 0.149) // #262626
        }
    }

    pub fn border_active(&self) -> Color {
        self.fg()
    }

    pub fn hover_bg(&self) -> Color {
        self.fg()
    }

    pub fn hover_fg(&self) -> Color {
        self.bg()
    }

    /// Thème iced de base : seuls les widgets non stylés (scrollbars) en
    /// dépendent, tout le reste est stylé explicitement.
    pub fn iced_theme(&self) -> Theme {
        if self.inverted {
            Theme::Light
        } else {
            Theme::Dark
        }
    }
}

fn flat(background: Option<Color>, border: Color) -> Border {
    let _ = background;
    Border {
        color: border,
        width: 1.0,
        radius: 0.0.into(),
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

/// Bloc Bento : fond secondaire + bordure 1px discrète.
pub fn card(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        background: bg(p.surface()),
        text_color: Some(p.fg()),
        border: flat(None, p.border()),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Cadre simple, sans fond.
pub fn frame(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        text_color: Some(p.fg()),
        border: flat(None, p.border()),
        snap: true,
        ..container::Style::default()
    }
}

/// Cadre accentué (bordure blanche).
pub fn frame_active(p: Palette) -> impl Fn(&Theme) -> container::Style + Copy {
    move |_| container::Style {
        text_color: Some(p.fg()),
        border: flat(None, p.border_active()),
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

// ---------------------------------------------------------------------------
// Boutons
// ---------------------------------------------------------------------------

fn button_style(
    background: Option<Color>,
    text: Color,
    border: Color,
) -> button::Style {
    button::Style {
        background: background.map(Background::Color),
        text_color: text,
        border: flat(background, border),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Bouton principal : contour blanc, inversion immédiate au survol.
pub fn solid(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| match status {
        button::Status::Hovered | button::Status::Pressed => {
            button_style(Some(p.bg()), p.fg(), p.fg())
        }
        _ => button_style(Some(p.fg()), p.bg(), p.fg()),
    }
}

/// Bouton fantôme : inversion au survol, sans fond au repos.
pub fn ghost(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| match status {
        button::Status::Hovered | button::Status::Pressed => {
            button_style(Some(p.hover_bg()), p.hover_fg(), p.hover_bg())
        }
        _ => button_style(None, p.fg(), p.border()),
    }
}

/// Bouton désactivé (gris de structure).
pub fn disabled(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, _| button_style(None, p.muted(), p.border())
}

/// Bouton de la barre latérale (icône seule, 80px de large).
pub fn nav(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style + Copy {
    move |_, status| {
        let hovered = matches!(
            status,
            button::Status::Hovered | button::Status::Pressed
        );
        if active || hovered {
            button_style(Some(p.hover_bg()), p.hover_fg(), p.hover_bg())
        } else {
            button_style(None, p.fg(), p.bg())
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
            background: Background::Color(p.surface()),
            border: flat(None, if focused { p.fg() } else { p.border() }),
            icon: p.muted(),
            placeholder: p.muted(),
            value: p.fg(),
            selection: Color { a: 0.25, ..p.fg() },
        }
    }
}

/// Barre ASCII de progression : `██████░░░░` (aucun widget animé).
pub fn ascii_bar(ratio: f32, width: usize) -> String {
    let ratio = ratio.clamp(0.0, 1.0);
    let filled = (ratio * width as f32).round() as usize;
    let mut out = String::with_capacity(width * 3);
    for i in 0..width {
        out.push(if i < filled { '█' } else { '░' });
    }
    out
}
