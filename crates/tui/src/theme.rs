use ratatui::style::{Color, Modifier, Style};

pub const BG0: Color = Color::Rgb(40, 40, 40);
pub const BG1: Color = Color::Rgb(60, 56, 54);
pub const BG2: Color = Color::Rgb(80, 73, 69);
pub const FG1: Color = Color::Rgb(235, 219, 178);
pub const FG4: Color = Color::Rgb(168, 153, 132);
pub const RED: Color = Color::Rgb(251, 73, 52);
pub const GREEN: Color = Color::Rgb(184, 187, 38);
pub const YELLOW: Color = Color::Rgb(250, 189, 47);
pub const BLUE: Color = Color::Rgb(131, 165, 152);
pub const PURPLE: Color = Color::Rgb(211, 134, 155);
pub const ORANGE: Color = Color::Rgb(254, 128, 25);

pub fn base() -> Style {
    Style::default().bg(BG0).fg(FG1)
}

pub fn muted() -> Style {
    Style::default().fg(FG4)
}

pub fn bold(color: Color) -> Style {
    Style::default().fg(color).add_modifier(Modifier::BOLD)
}

pub fn border(focused: bool) -> Style {
    if focused {
        bold(ORANGE)
    } else {
        Style::default().fg(BG2)
    }
}

pub fn selected() -> Style {
    Style::default()
        .bg(BG1)
        .fg(YELLOW)
        .add_modifier(Modifier::BOLD)
}
