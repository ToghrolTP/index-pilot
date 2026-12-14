use ratatui::style::{Color, Modifier, Style};

pub const BG0: Color = Color::Rgb(40, 40, 40); // #282828
pub const BG1: Color = Color::Rgb(60, 56, 54); // #3c3836
pub const BG2: Color = Color::Rgb(80, 73, 69); // #504945
pub const FG1: Color = Color::Rgb(235, 219, 178); // #ebdbb2
pub const FG4: Color = Color::Rgb(168, 153, 132); // #a89984
pub const RED: Color = Color::Rgb(251, 73, 52); // #fb4934
pub const GREEN: Color = Color::Rgb(184, 187, 38); // #b8bb26
pub const YELLOW: Color = Color::Rgb(250, 189, 47); // #fabd2f
pub const BLUE: Color = Color::Rgb(131, 165, 152); // #83a598
pub const PURPLE: Color = Color::Rgb(211, 134, 155); // #d3869b
pub const ORANGE: Color = Color::Rgb(254, 128, 25); // #fe8019

pub fn base() -> Style {
    Style::default().bg(BG0).fg(FG1)
}

pub fn muted() -> Style {
    Style::default().fg(FG4)
}

pub fn border(focused: bool) -> Style {
    if focused {
        Style::default().fg(ORANGE).add_modifier(Modifier::BOLD)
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

pub fn title(focused: bool) -> Style {
    if focused {
        Style::default().fg(ORANGE).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(FG4)
    }
}
